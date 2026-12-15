//! A person's view of a session: live frames, control and input, kept open
//! across dropped connections.
//!
//! [`Viewer::open`] streams a session for one person, with that person's own
//! credential (a human actor token with `media:view`). It:
//!
//! - opens a stream ticket and its event stream, and opens new ones when the
//!   connection drops, waiting longer after each failure (with jitter) up to
//!   [`ViewerOptions::longest_retry`];
//! - stops for good when the runtime refuses the credential, the session
//!   ends, or [`Viewer::close`] is called;
//! - keeps only the latest frame, as the runtime does;
//! - aims input at the latest frame's viewport and the control epoch the
//!   person last saw, and sends it in order. Input aimed before a change of
//!   control or size is refused by the runtime, not misapplied.
//!
//! It never takes control by itself. When the person's last stream drops
//! while they hold control, the runtime leaves control with nobody
//! (`disconnected`), and the viewer only shows that. The person resumes with
//! [`Viewer::resume_control`].
//!
//! Private mode is the runtime's: agents' and the application's views stop.
//! People the application has given a viewing token for the session keep
//! theirs.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use futures::StreamExt;
use serde_json::Value;
use tokio::sync::{watch, Mutex};

use syndeo_runtime_core::control::{Caller, ControlView};
use syndeo_runtime_core::error::{ErrorCode, Retry};
use syndeo_runtime_core::ids::{ActorId, Epoch, SessionId};
use syndeo_runtime_core::model::*;

use crate::{Client, ClientError, Result};

#[derive(Clone, Debug)]
pub struct ViewerOptions {
    /// Frames a second to ask for (1 to 30).
    pub max_fps: u8,
    /// The wait before the first reconnection; it doubles with each failure.
    pub first_retry: Duration,
    /// The longest wait between reconnections.
    pub longest_retry: Duration,
}

impl Default for ViewerOptions {
    fn default() -> Self {
        ViewerOptions {
            max_fps: 10,
            first_retry: Duration::from_millis(250),
            longest_retry: Duration::from_secs(8),
        }
    }
}

/// The viewer's connection.
#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    /// Opening a stream.
    Connecting,
    /// The stream is open.
    Live,
    /// The connection dropped or could not be opened; another try follows.
    Retrying {
        attempt: u32,
        after: Duration,
        cause: String,
    },
    /// The viewer has stopped and will not reconnect.
    Closed(Closure),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Closure {
    /// The session ended.
    Ended,
    /// The runtime refused this credential; trying again would not change
    /// that.
    Refused {
        code: Option<ErrorCode>,
        message: String,
    },
    /// [`Viewer::close`] was called.
    Closed,
}

/// What a viewer shows besides frames.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewState {
    pub link: Link,
    /// The control state last seen, from the stream or from this viewer's
    /// own control calls.
    pub control: Option<ControlView>,
    /// Why the runtime last stopped this viewer's media, if it said.
    pub revoked: Option<String>,
    /// Streams opened so far. More than one means the viewer reconnected.
    pub connections: u32,
}

impl ViewState {
    /// Whether `person` holds control, as last seen.
    pub fn holds_control(&self, person: &ActorId) -> bool {
        self.control
            .as_ref()
            .is_some_and(|c| c.holder == Some(Caller::Human(person.clone())))
    }
}

/// One frame, decoded from the stream's base64.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewFrame {
    pub seq: u64,
    pub viewport_revision: u64,
    pub width: u32,
    pub height: u32,
    pub format: ImageFormat,
    /// The encoded image (PNG or JPEG, per `format`).
    pub image: Arc<Vec<u8>>,
}

pub struct Viewer {
    client: Client,
    session: SessionId,
    state: Arc<watch::Sender<ViewState>>,
    frames: watch::Receiver<Option<ViewFrame>>,
    /// The last input sequence number used. Held while input is sent, so
    /// input reaches the runtime in the order it was given.
    input: Mutex<u64>,
    stop: watch::Sender<bool>,
    task: tokio::task::JoinHandle<()>,
}

impl Viewer {
    /// Start viewing `session` with `client`'s credential.
    pub fn open(client: Client, session: SessionId, options: ViewerOptions) -> Viewer {
        let state = Arc::new(watch::Sender::new(ViewState {
            link: Link::Connecting,
            control: None,
            revoked: None,
            connections: 0,
        }));
        let (frames_tx, frames) = watch::channel(None);
        let (stop, stop_rx) = watch::channel(false);
        let task = tokio::spawn(run(
            client.clone(),
            session.clone(),
            options,
            state.clone(),
            frames_tx,
            stop_rx,
        ));
        Viewer {
            client,
            session,
            state,
            frames,
            input: Mutex::new(0),
            stop,
            task,
        }
    }

    /// The viewer's state; it changes as the stream and control change.
    pub fn state(&self) -> watch::Receiver<ViewState> {
        self.state.subscribe()
    }

    /// The latest frame. Older frames are dropped, not queued.
    pub fn frames(&self) -> watch::Receiver<Option<ViewFrame>> {
        self.frames.clone()
    }

    /// Stop viewing. If this person holds control, the runtime leaves it
    /// with nobody until they resume.
    pub async fn close(self) {
        let _ = self.stop.send(true);
        let _ = self.task.await;
    }

    // ------------------------------------------------------------ control

    /// Take control now, in private mode if `private`.
    pub async fn take_control(&self, private: bool) -> Result<ControlChange> {
        let c = self
            .client
            .request_control(&self.session, RequestControl::Take { private })
            .await;
        self.saw(c)
    }

    /// Resume control this person held when their connection dropped.
    pub async fn resume_control(&self) -> Result<ControlChange> {
        let c = self
            .client
            .transfer_control(&self.session, TransferControl::Reconnect)
            .await;
        self.saw(c)
    }

    /// Offer control to an agent. The agent must read the page and accept.
    pub async fn offer_to(&self, agent: &ActorId) -> Result<ControlChange> {
        let c = self
            .client
            .transfer_control(
                &self.session,
                TransferControl::Offer {
                    agent: agent.clone(),
                },
            )
            .await;
        self.saw(c)
    }

    pub async fn enter_private(&self) -> Result<ControlChange> {
        let c = self.client.enter_private(&self.session).await;
        self.saw(c)
    }

    pub async fn exit_private(&self) -> Result<ControlChange> {
        let c = self.client.exit_private(&self.session).await;
        self.saw(c)
    }

    /// Let agents and the application observe again after private mode.
    pub async fn allow_agent_observation(&self) -> Result<ControlChange> {
        let c = self.client.allow_agent_observation(&self.session).await;
        self.saw(c)
    }

    pub async fn release_control(&self) -> Result<ControlChange> {
        let c = self.client.release_control(&self.session).await;
        self.saw(c)
    }

    fn saw(&self, change: Result<ControlChange>) -> Result<ControlChange> {
        if let Ok(c) = &change {
            note_control(&self.state, c.control.clone());
        }
        change
    }

    // ------------------------------------------------------------ input

    /// Pointer input, in CSS pixels of the latest frame.
    pub async fn pointer(&self, events: Vec<PointerEvent>) -> Result<InputAccepted> {
        let (epoch, viewport) = self.aim()?;
        self.in_order(|seq| {
            self.client
                .pointer(&self.session, epoch, viewport, seq, events.clone())
        })
        .await
    }

    /// Keyboard input.
    pub async fn keys(&self, events: Vec<KeyEvent>) -> Result<InputAccepted> {
        let (epoch, _) = self.aim()?;
        self.in_order(|seq| {
            self.client
                .keyboard(&self.session, epoch, seq, events.clone())
        })
        .await
    }

    /// The epoch the person last saw, and the viewport of the latest frame.
    fn aim(&self) -> Result<(Epoch, u64)> {
        let epoch = self
            .state
            .borrow()
            .control
            .as_ref()
            .map(|c| c.epoch)
            .ok_or(ClientError::NotReady("no control state has arrived yet"))?;
        let viewport = self
            .frames
            .borrow()
            .as_ref()
            .map(|f| f.viewport_revision)
            .ok_or(ClientError::NotReady("no frame has arrived yet"))?;
        Ok((epoch, viewport))
    }

    /// Send input with the next sequence number. Another viewer with the
    /// same credential may have sent later numbers; the runtime then refuses
    /// before any effect and says the last it saw, and the input is sent
    /// once more, numbered after it.
    async fn in_order<F, Fut>(&self, send: F) -> Result<InputAccepted>
    where
        F: Fn(u64) -> Fut,
        Fut: Future<Output = Result<InputAccepted>>,
    {
        let mut last = self.input.lock().await;
        *last += 1;
        match send(*last).await {
            Err(ClientError::Api(e)) if e.code == ErrorCode::InvalidRequest => {
                match e.detail.get("last_seq").and_then(Value::as_u64) {
                    Some(theirs) if theirs >= *last => {
                        *last = theirs + 1;
                        send(*last).await
                    }
                    _ => Err(ClientError::Api(e)),
                }
            }
            other => other,
        }
    }
}

/// Keep the newest control view: a later epoch, or the same epoch seen later.
fn note_control(state: &watch::Sender<ViewState>, view: ControlView) {
    state.send_if_modified(|s| {
        let newer = s.control.as_ref().is_none_or(|c| view.epoch >= c.epoch);
        if newer && s.control.as_ref() != Some(&view) {
            s.control = Some(view);
            true
        } else {
            false
        }
    });
}

/// A left click at `(x, y)`: move, press, release.
pub fn click_at(x: f64, y: f64) -> Vec<PointerEvent> {
    let ev = |kind, button, click_count| PointerEvent {
        kind,
        x,
        y,
        button,
        click_count,
        delta_x: 0.0,
        delta_y: 0.0,
        modifiers: 0,
    };
    vec![
        ev(PointerKind::Move, Button::None, 0),
        ev(PointerKind::Down, Button::Left, 1),
        ev(PointerKind::Up, Button::Left, 1),
    ]
}

enum Outcome {
    /// Try again, after at least this long if the runtime said so.
    Dropped {
        cause: String,
        at_least: Option<Duration>,
    },
    Stop(Closure),
}

async fn run(
    client: Client,
    session: SessionId,
    options: ViewerOptions,
    state: Arc<watch::Sender<ViewState>>,
    frames: watch::Sender<Option<ViewFrame>>,
    mut stop: watch::Receiver<bool>,
) {
    let mut attempt = 0u32;
    loop {
        let outcome = tokio::select! {
            biased;
            _ = stop.changed() => Outcome::Stop(Closure::Closed),
            o = stream_once(&client, &session, &options, &state, &frames, &mut attempt) => o,
        };
        let (cause, at_least) = match outcome {
            Outcome::Stop(closure) => {
                state.send_modify(|s| s.link = Link::Closed(closure));
                return;
            }
            Outcome::Dropped { cause, at_least } => (cause, at_least),
        };
        attempt += 1;
        let after = backoff(attempt, &options).max(at_least.unwrap_or_default());
        state.send_modify(|s| {
            s.link = Link::Retrying {
                attempt,
                after,
                cause,
            }
        });
        tokio::select! {
            biased;
            _ = stop.changed() => {
                state.send_modify(|s| s.link = Link::Closed(Closure::Closed));
                return;
            }
            _ = tokio::time::sleep(after) => {}
        }
    }
}

/// Open one stream and follow it until it ends.
async fn stream_once(
    client: &Client,
    session: &SessionId,
    options: &ViewerOptions,
    state: &watch::Sender<ViewState>,
    frames: &watch::Sender<Option<ViewFrame>>,
    attempt: &mut u32,
) -> Outcome {
    let opened = async {
        let ticket = client.start_stream(session, options.max_fps).await?;
        client.events(&ticket.events_path).await
    }
    .await;
    let events = match opened {
        Ok(events) => events,
        Err(e) => return refused_or_dropped(e),
    };
    futures::pin_mut!(events);
    state.send_modify(|s| {
        s.link = Link::Live;
        s.connections += 1;
        s.revoked = None;
    });
    while let Some(item) = events.next().await {
        match item {
            Ok(StreamMessage::Frame {
                seq,
                viewport_revision,
                width,
                height,
                format,
                data,
            }) => {
                let Ok(image) = base64::engine::general_purpose::STANDARD.decode(data) else {
                    return Outcome::Dropped {
                        cause: "a frame was not base64".into(),
                        at_least: None,
                    };
                };
                *attempt = 0;
                frames.send_replace(Some(ViewFrame {
                    seq,
                    viewport_revision,
                    width,
                    height,
                    format,
                    image: Arc::new(image),
                }));
            }
            Ok(StreamMessage::Control { control }) => {
                *attempt = 0;
                note_control(state, control);
            }
            Ok(StreamMessage::Revoked { reason }) => {
                state.send_modify(|s| s.revoked = Some(reason.clone()));
                // Opening again either succeeds, if what stopped the media
                // has passed, or is refused, which closes the viewer.
                return Outcome::Dropped {
                    cause: format!("revoked: {reason}"),
                    at_least: None,
                };
            }
            Ok(StreamMessage::Ended) => return Outcome::Stop(Closure::Ended),
            Err(e) => {
                return Outcome::Dropped {
                    cause: e.to_string(),
                    at_least: None,
                }
            }
        }
    }
    Outcome::Dropped {
        cause: "the stream closed".into(),
        at_least: None,
    }
}

/// Transport failures, and refusals that pass with time, are tried again.
/// Every other refusal stops the viewer.
fn refused_or_dropped(e: ClientError) -> Outcome {
    match &e {
        ClientError::Api(a)
            if a.retry == Retry::Safe
                || matches!(
                    a.code,
                    ErrorCode::RateLimited
                        | ErrorCode::ResourceExhausted
                        | ErrorCode::SessionUnavailable
                ) =>
        {
            let at_least = a
                .detail
                .get("retry_after_ms")
                .and_then(Value::as_u64)
                .map(Duration::from_millis);
            Outcome::Dropped {
                cause: e.to_string(),
                at_least,
            }
        }
        ClientError::Api(a) => Outcome::Stop(Closure::Refused {
            code: Some(a.code),
            message: a.message.clone(),
        }),
        ClientError::Transport(_) | ClientError::Decode(_) => Outcome::Dropped {
            cause: e.to_string(),
            at_least: None,
        },
        ClientError::UnknownOperation(_) | ClientError::NotReady(_) => {
            Outcome::Stop(Closure::Refused {
                code: None,
                message: e.to_string(),
            })
        }
    }
}

/// Half the doubled wait, plus a random part of the other half.
fn backoff(attempt: u32, options: &ViewerOptions) -> Duration {
    let doubled = options
        .first_retry
        .saturating_mul(1u32 << attempt.saturating_sub(1).min(16))
        .min(options.longest_retry);
    let half = doubled / 2;
    let mut b = [0u8; 8];
    getrandom::fill(&mut b).expect("the operating system's random source");
    let spread = half.as_nanos() as u64;
    let jitter = if spread == 0 {
        0
    } else {
        u64::from_le_bytes(b) % (spread + 1)
    };
    half + Duration::from_nanos(jitter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_double_up_to_the_longest_and_never_fall_below_half() {
        let o = ViewerOptions {
            max_fps: 10,
            first_retry: Duration::from_millis(100),
            longest_retry: Duration::from_millis(1000),
        };
        for (attempt, full) in [
            (1, 100),
            (2, 200),
            (3, 400),
            (4, 800),
            (5, 1000),
            (40, 1000),
        ] {
            for _ in 0..50 {
                let d = backoff(attempt, &o).as_millis() as u64;
                assert!((full / 2..=full).contains(&d), "attempt {attempt}: {d} ms");
            }
        }
    }

    fn view(epoch: u64, private: bool) -> ControlView {
        ControlView {
            phase: syndeo_runtime_core::control::Phase::HumanControlled,
            epoch: Epoch(epoch),
            holder: None,
            offered_to: None,
            private,
            agent_observation: true,
        }
    }

    #[test]
    fn an_older_control_view_never_replaces_a_newer_one() {
        let state = watch::Sender::new(ViewState {
            link: Link::Live,
            control: None,
            revoked: None,
            connections: 1,
        });
        note_control(&state, view(5, false));
        note_control(&state, view(4, true));
        assert_eq!(state.borrow().control, Some(view(5, false)));
        note_control(&state, view(5, true));
        assert_eq!(state.borrow().control, Some(view(5, true)));
        note_control(&state, view(6, false));
        assert_eq!(state.borrow().control, Some(view(6, false)));
    }

    #[test]
    fn refusals_that_pass_with_time_are_retried_and_others_stop() {
        use syndeo_runtime_core::error::ApiError;
        let api = |code| ClientError::Api(ApiError::new(code, "x"));
        for code in [
            ErrorCode::RateLimited,
            ErrorCode::ResourceExhausted,
            ErrorCode::SessionUnavailable,
            ErrorCode::Internal,
            ErrorCode::RequestTimeout,
        ] {
            assert!(
                matches!(refused_or_dropped(api(code)), Outcome::Dropped { .. }),
                "{code:?}"
            );
        }
        for code in [
            ErrorCode::Unauthenticated,
            ErrorCode::Forbidden,
            ErrorCode::NotFound,
            ErrorCode::ObservationRevoked,
            ErrorCode::ControlConflict,
        ] {
            assert!(
                matches!(refused_or_dropped(api(code)), Outcome::Stop(_)),
                "{code:?}"
            );
        }
        assert!(matches!(
            refused_or_dropped(ClientError::Transport("reset".into())),
            Outcome::Dropped { .. }
        ));
    }
}
