//! The human viewer (`syndeo_runtime_client::viewer`) against the runtime
//! process over TLS.
//!
//! The engine is the mock, whose frames are synthetic test cards labelled
//! SYNTHETIC FRAME - NO BROWSER (`src/synthetic.rs`). A card shows the last
//! pointer position the engine received, and nothing typed. These tests
//! establish the viewer's authentication, streaming, input, takeover,
//! private mode and reconnection. They say nothing about any browser.

mod support;

use std::time::Duration;
use support::*;
use syndeo_runtime::synthetic;
use syndeo_runtime_client::viewer::{
    click_at, Closure, Link, ViewFrame, ViewState, Viewer, ViewerOptions,
};
use syndeo_runtime_client::{Client, ClientError};
use syndeo_runtime_core::control::{Caller, Phase};
use syndeo_runtime_core::error::ErrorCode;
use syndeo_runtime_core::ids::{ActorId, SessionId};
use syndeo_runtime_core::model::*;

const PERSON: &str = "act_person1";
const AGENT: &str = "act_agent1";
const SECRET: &str = "SYNTH-SECRET-7f3a9c";
const WAIT: Duration = Duration::from_secs(20);

fn code<T: std::fmt::Debug>(r: Result<T, ClientError>) -> ErrorCode {
    match r {
        Err(e) => e.code().unwrap_or_else(|| panic!("not an API error: {e}")),
        Ok(v) => panic!("expected an error, got {v:?}"),
    }
}

fn quick() -> ViewerOptions {
    ViewerOptions {
        max_fps: 20,
        first_retry: Duration::from_millis(50),
        longest_retry: Duration::from_millis(400),
    }
}

async fn new_session(app: &Client) -> SessionId {
    app.create_session(&CreateSession {
        profile: ProfileKind::Ephemeral,
        viewport: Viewport::default(),
        network: NetworkPolicy {
            allow_origins: vec!["https://forms.example".into()],
            deny_origins: vec![],
            downloads: false,
        },
        label: Some("viewer".into()),
        locale: None,
        idle_timeout_s: None,
        open: true,
    })
    .await
    .unwrap()
    .id
}

fn person() -> ActorId {
    ActorId::parse(PERSON).unwrap()
}

fn agent_id() -> ActorId {
    ActorId::parse(AGENT).unwrap()
}

async fn state_where(v: &Viewer, what: &str, f: impl Fn(&ViewState) -> bool) -> ViewState {
    let mut rx = v.state();
    let r = tokio::time::timeout(WAIT, rx.wait_for(|s| f(s))).await;
    match r {
        Ok(Ok(s)) => s.clone(),
        _ => panic!(
            "timed out waiting for {what}; last state: {:?}",
            *v.state().borrow()
        ),
    }
}

async fn live(v: &Viewer) -> ViewState {
    state_where(v, "the viewer to be live with control state", |s| {
        s.link == Link::Live && s.control.is_some()
    })
    .await
}

fn pixel(f: &ViewFrame, x: u32, y: u32) -> [u8; 3] {
    let (w, h, rgb) = png_pixels(&f.image);
    assert_eq!((w, h), (f.width, f.height), "the frame's stated size");
    let i = ((y * w + x) * 3) as usize;
    [rgb[i], rgb[i + 1], rgb[i + 2]]
}

/// The first frame from `v` that `f` accepts.
async fn frame_where(v: &Viewer, what: &str, f: impl Fn(&ViewFrame) -> bool) -> ViewFrame {
    let mut rx = v.frames();
    let found = tokio::time::timeout(WAIT, async {
        loop {
            if let Some(frame) = rx.borrow_and_update().clone() {
                if f(&frame) {
                    return frame;
                }
            }
            rx.changed().await.expect("the viewer is gone");
        }
    })
    .await;
    found.unwrap_or_else(|_| panic!("timed out waiting for {what}"))
}

fn marked_at(f: &ViewFrame, x: u32, y: u32) -> bool {
    pixel(f, x, y) == synthetic::POINTER_RGB
}

fn refused(s: &ViewState) -> Option<ErrorCode> {
    match &s.link {
        Link::Closed(Closure::Refused { code, .. }) => *code,
        _ => None,
    }
}

/// Frames reach the person with their own credential, are labelled as
/// synthetic, and keep coming. A credential that may not view the session
/// gets nothing, and the viewer stops instead of retrying.
#[tokio::test(flavor = "multi_thread")]
async fn a_person_sees_labelled_synthetic_frames_with_their_own_credential_only() {
    let server = Server::start("mock", vec![]);
    let app = &server.a.app;
    let s = new_session(app).await;
    let other = new_session(app).await;
    let human = server
        .actor(
            ActorKind::Human,
            PERSON,
            HUMAN_SCOPES,
            Some(vec![s.clone()]),
        )
        .await;
    let v = Viewer::open(human.clone(), s.clone(), quick());
    let state = live(&v).await;
    assert_eq!(state.connections, 1);
    let first = frame_where(&v, "a frame", |_| true).await;
    assert_eq!(first.format, ImageFormat::Png);
    assert_eq!(
        (first.width, first.height),
        (synthetic::WIDTH, synthetic::HEIGHT)
    );
    assert_eq!(pixel(&first, 2, 2), synthetic::BAND_RGB, "the label band");
    assert_eq!(
        pixel(&first, 16, 11),
        synthetic::TEXT_RGB,
        "the label's first letter"
    );
    let later = frame_where(&v, "a later frame", |f| f.seq > first.seq).await;
    assert!(later.seq > first.seq);

    // Credentials that may not view this session.
    let forged = Viewer::open(
        human.as_token("syh_0000000000000000000000000000000000000000000"),
        s.clone(),
        quick(),
    );
    let elsewhere = Viewer::open(
        server
            .actor(
                ActorKind::Human,
                "act_person2",
                HUMAN_SCOPES,
                Some(vec![other.clone()]),
            )
            .await,
        s.clone(),
        quick(),
    );
    let blind = Viewer::open(
        server
            .actor(ActorKind::Agent, AGENT, &["sessions:read", "control"], None)
            .await,
        s.clone(),
        quick(),
    );
    let other_tenant = Viewer::open(server.b.app.clone(), s.clone(), quick());
    for (v, what, expected) in [
        (&forged, "a forged token", ErrorCode::Unauthenticated),
        (
            &elsewhere,
            "a person's token for another session, which is not told this one exists",
            ErrorCode::NotFound,
        ),
        (&blind, "an agent without media:view", ErrorCode::Forbidden),
        (
            &other_tenant,
            "another tenant's application",
            ErrorCode::NotFound,
        ),
    ] {
        let st = state_where(v, what, |s| matches!(s.link, Link::Closed(_))).await;
        assert_eq!(refused(&st), Some(expected), "{what}: {st:?}");
        assert_eq!(st.connections, 0, "{what}: no stream opened");
        assert!(v.frames().borrow().is_none(), "{what}: no frame");
    }
    v.close().await;
}

/// The person's input reaches the engine and shows in the next frames. Two
/// viewers with one credential keep their input in order between them.
#[tokio::test(flavor = "multi_thread")]
async fn the_persons_input_reaches_the_engine_and_shows_in_the_next_frame() {
    let server = Server::start("mock", vec![]);
    let s = new_session(&server.a.app).await;
    let human = server
        .actor(ActorKind::Human, PERSON, HUMAN_SCOPES, None)
        .await;
    let v = Viewer::open(human.clone(), s.clone(), quick());
    live(&v).await;
    frame_where(&v, "a frame", |_| true).await;
    let taken = v.take_control(false).await.unwrap();
    assert_eq!(taken.control.phase, Phase::HumanControlled);
    assert!(v.state().borrow().holds_control(&person()));

    let sent = v.pointer(click_at(320.0, 250.0)).await.unwrap();
    assert_eq!(sent.delivered, 3);
    frame_where(&v, "the click at (320, 250)", |f| marked_at(f, 320, 250)).await;
    v.pointer(click_at(100.0, 300.0)).await.unwrap();
    let moved = frame_where(&v, "the click at (100, 300)", |f| marked_at(f, 100, 300)).await;
    assert!(
        !marked_at(&moved, 320, 250),
        "the old position is no longer marked"
    );
    v.keys(vec![KeyEvent::Text {
        text: "hello".into(),
    }])
    .await
    .unwrap();

    // A second viewer with the same credential starts numbering from one;
    // the runtime refuses that before any effect, and the viewer numbers
    // after the last it was told.
    let v2 = Viewer::open(human.clone(), s.clone(), quick());
    live(&v2).await;
    frame_where(&v2, "a frame", |_| true).await;
    v2.pointer(click_at(200.0, 120.0)).await.unwrap();
    frame_where(&v, "the second viewer's click", |f| marked_at(f, 200, 120)).await;
    v.pointer(click_at(400.0, 200.0)).await.unwrap();
    frame_where(&v2, "the first viewer's click", |f| marked_at(f, 400, 200)).await;

    // Input aimed at a viewport that is not the current one is refused.
    let epoch = v.state().borrow().control.as_ref().unwrap().epoch;
    assert_eq!(
        code(
            human
                .pointer(&s, epoch, 999, 1_000_000, click_at(1.0, 1.0))
                .await
        ),
        ErrorCode::StaleViewport
    );
    v2.close().await;
    v.close().await;
}

/// A person takes over from the agent: the person's viewer holds control at
/// a new epoch, and the agent's input is refused at both epochs.
#[tokio::test(flavor = "multi_thread")]
async fn a_person_takes_over_from_the_agent_and_the_agent_is_fenced() {
    let server = Server::start("mock", vec![]);
    let app = &server.a.app;
    let s = new_session(app).await;
    let agent = server
        .actor(ActorKind::Agent, AGENT, AGENT_SCOPES, None)
        .await;
    let human = server
        .actor(ActorKind::Human, PERSON, HUMAN_SCOPES, None)
        .await;
    let assigned = app.assign(&s, &agent_id()).await.unwrap();
    let agents_epoch = assigned.control.epoch;
    let agents_view = Viewer::open(agent.clone(), s.clone(), quick());
    let v = Viewer::open(human.clone(), s.clone(), quick());
    live(&agents_view).await;
    state_where(&v, "the agent shown holding control", |s| {
        s.control.as_ref().and_then(|c| c.holder.clone()) == Some(Caller::Agent(agent_id()))
    })
    .await;
    agent
        .keyboard(
            &s,
            agents_epoch,
            1,
            vec![KeyEvent::Text { text: "a".into() }],
        )
        .await
        .unwrap();

    frame_where(&v, "a frame", |_| true).await;
    let taken = v.take_control(false).await.unwrap();
    assert!(taken.control.epoch > agents_epoch, "the epoch moves");
    assert!(v.state().borrow().holds_control(&person()));
    assert_eq!(
        code(
            agent
                .keyboard(
                    &s,
                    agents_epoch,
                    2,
                    vec![KeyEvent::Text { text: "b".into() }]
                )
                .await
        ),
        ErrorCode::StaleEpoch
    );
    assert_eq!(
        code(
            agent
                .keyboard(
                    &s,
                    taken.control.epoch,
                    3,
                    vec![KeyEvent::Text { text: "c".into() }]
                )
                .await
        ),
        ErrorCode::NotController
    );
    // The agent still watches outside private mode, and sees the change.
    state_where(&agents_view, "the agent's view of the takeover", |s| {
        s.control.as_ref().and_then(|c| c.holder.clone()) == Some(Caller::Human(person()))
    })
    .await;
    v.pointer(click_at(50.0, 60.0)).await.unwrap();
    frame_where(&agents_view, "the person's click, seen by the agent", |f| {
        marked_at(f, 50, 60)
    })
    .await;
    agents_view.close().await;
    v.close().await;
}

/// In private mode the person keeps seeing and acting. The agent's and the
/// application's viewers stop and cannot reopen, and stay stopped after
/// private mode ends until the person allows observation again.
#[tokio::test(flavor = "multi_thread")]
async fn in_private_mode_the_person_keeps_viewing_and_the_agent_and_application_see_nothing() {
    let server = Server::start("mock", vec![]);
    let app = &server.a.app;
    let s = new_session(app).await;
    let agent = server
        .actor(ActorKind::Agent, AGENT, AGENT_SCOPES, None)
        .await;
    let human = server
        .actor(ActorKind::Human, PERSON, HUMAN_SCOPES, None)
        .await;
    app.assign(&s, &agent_id()).await.unwrap();
    let agents_view = Viewer::open(agent.clone(), s.clone(), quick());
    let apps_view = Viewer::open(app.clone(), s.clone(), quick());
    let v = Viewer::open(human.clone(), s.clone(), quick());
    for w in [&agents_view, &apps_view, &v] {
        live(w).await;
        frame_where(w, "a frame", |_| true).await;
    }

    v.take_control(true).await.unwrap();
    let entered = v.frames().borrow().as_ref().unwrap().seq;
    for (w, who) in [(&agents_view, "the agent"), (&apps_view, "the application")] {
        let st = state_where(w, who, |s| matches!(s.link, Link::Closed(_))).await;
        assert!(st.revoked.is_some(), "{who} was told: {st:?}");
        assert_eq!(
            refused(&st),
            Some(ErrorCode::ObservationRevoked),
            "{who}: {st:?}"
        );
    }
    let stopped = (
        agents_view.frames().borrow().as_ref().unwrap().seq,
        apps_view.frames().borrow().as_ref().unwrap().seq,
    );

    // The person goes on seeing, and acting.
    frame_where(&v, "frames after entering private mode", |f| {
        f.seq > entered + 5
    })
    .await;
    v.pointer(click_at(300.0, 300.0)).await.unwrap();
    frame_where(&v, "the person's click in private mode", |f| {
        marked_at(f, 300, 300)
    })
    .await;
    v.keys(vec![KeyEvent::Text {
        text: SECRET.into(),
    }])
    .await
    .unwrap();
    assert_eq!(
        (
            agents_view.frames().borrow().as_ref().unwrap().seq,
            apps_view.frames().borrow().as_ref().unwrap().seq,
        ),
        stopped,
        "no frame reached the agent or the application after private mode began"
    );
    assert!(
        !server.audit_log().contains(SECRET),
        "nothing typed is audited"
    );

    // Leaving private mode does not give the agent its view back.
    v.exit_private().await.unwrap();
    let again = Viewer::open(agent.clone(), s.clone(), quick());
    let st = state_where(&again, "the agent refused", |s| {
        matches!(s.link, Link::Closed(_))
    })
    .await;
    assert_eq!(refused(&st), Some(ErrorCode::ObservationRevoked));
    // Until the person allows it.
    v.allow_agent_observation().await.unwrap();
    let restored = Viewer::open(agent.clone(), s.clone(), quick());
    live(&restored).await;
    frame_where(
        &restored,
        "the person's click, after observation is allowed",
        |f| marked_at(f, 300, 300),
    )
    .await;
    for w in [agents_view, apps_view, again, restored, v] {
        w.close().await;
    }
}

/// When the person's connection drops, the runtime leaves control with
/// nobody. The viewer reconnects by itself but does not resume control; the
/// agent and the application cannot take it meanwhile; the person resumes.
#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_connection_leaves_control_with_nobody_until_the_person_resumes() {
    let server = Server::start("mock", vec![]);
    let app = &server.a.app;
    let s = new_session(app).await;
    let agent = server
        .actor(ActorKind::Agent, AGENT, AGENT_SCOPES, None)
        .await;
    let human = server
        .actor(ActorKind::Human, PERSON, HUMAN_SCOPES, None)
        .await;
    app.assign(&s, &agent_id()).await.unwrap();
    let relay = Relay::start(&server.base).await;
    let v = Viewer::open(human.with_base(&relay.base()), s.clone(), quick());
    live(&v).await;
    frame_where(&v, "a frame", |_| true).await;
    let taken = v.take_control(true).await.unwrap();

    // The network fails, and stays down for a while.
    relay.set_down(true);
    relay.sever();
    state_where(
        &v,
        "repeated reconnection attempts",
        |s| matches!(s.link, Link::Retrying { attempt, .. } if attempt >= 3),
    )
    .await;
    eventually("the runtime to notice the drop", WAIT, || async {
        app.get_session(&s)
            .await
            .map(|i| i.control.phase == Phase::Disconnected)
            .unwrap_or(false)
    })
    .await;
    let away = app.get_session(&s).await.unwrap().control;
    assert!(away.holder.is_none(), "nobody holds control");
    assert!(away.private, "private mode holds while the person is away");
    assert_eq!(
        code(app.assign(&s, &agent_id()).await),
        ErrorCode::ControlConflict
    );
    assert_eq!(
        code(
            agent
                .keyboard(&s, away.epoch, 1, vec![KeyEvent::Text { text: "x".into() }])
                .await
        ),
        ErrorCode::NotController
    );

    // The network comes back. The viewer reconnects and shows that nobody
    // holds control; it does not take control back by itself.
    relay.set_down(false);
    let back = state_where(&v, "the viewer back with the disconnected state", |s| {
        s.link == Link::Live
            && s.connections == 2
            && s.control.as_ref().map(|c| c.phase) == Some(Phase::Disconnected)
    })
    .await;
    assert!(!back.holds_control(&person()));
    let seq = v.frames().borrow().as_ref().unwrap().seq;
    frame_where(&v, "frames again", |f| f.seq > seq).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(
        app.get_session(&s).await.unwrap().control.phase,
        Phase::Disconnected,
        "nothing resumed by itself"
    );
    assert_eq!(
        code(v.pointer(click_at(10.0, 10.0)).await),
        ErrorCode::NotController,
        "input is refused while nobody holds control"
    );

    let resumed = v.resume_control().await.unwrap();
    assert_eq!(resumed.control.phase, Phase::HumanControlled);
    assert!(resumed.control.epoch > taken.control.epoch);
    v.pointer(click_at(222.0, 111.0)).await.unwrap();
    frame_where(&v, "the click after resuming", |f| marked_at(f, 222, 111)).await;
    v.close().await;
}

/// A viewer stops for good when its token is revoked or its session is
/// deleted, and closing a viewer that holds control leaves control with
/// nobody.
#[tokio::test(flavor = "multi_thread")]
async fn a_viewer_stops_when_its_token_is_revoked_or_its_session_is_deleted() {
    let server = Server::start("mock", vec![]);
    let app = &server.a.app;
    let s = new_session(app).await;
    let human = server
        .actor(ActorKind::Human, PERSON, HUMAN_SCOPES, None)
        .await;
    let v = Viewer::open(human.clone(), s.clone(), quick());
    live(&v).await;
    app.call("revoke_actor", &[("actor", PERSON)], None, None)
        .await
        .unwrap();
    let st = state_where(&v, "the revoked viewer to stop", |s| {
        matches!(s.link, Link::Closed(_))
    })
    .await;
    assert_eq!(refused(&st), Some(ErrorCode::Unauthenticated), "{st:?}");
    v.close().await;

    let s2 = new_session(app).await;
    let human2 = server
        .actor(ActorKind::Human, "act_person2", HUMAN_SCOPES, None)
        .await;
    let v2 = Viewer::open(human2.clone(), s2.clone(), quick());
    live(&v2).await;
    app.delete_session(&s2).await.unwrap();
    let st = state_where(&v2, "the viewer of a deleted session to stop", |s| {
        matches!(s.link, Link::Closed(_))
    })
    .await;
    assert!(
        matches!(
            st.link,
            Link::Closed(Closure::Ended)
                | Link::Closed(Closure::Refused {
                    code: Some(ErrorCode::NotFound),
                    ..
                })
        ),
        "{st:?}"
    );
    v2.close().await;

    let s3 = new_session(app).await;
    let v3 = Viewer::open(human2.clone(), s3.clone(), quick());
    live(&v3).await;
    v3.take_control(false).await.unwrap();
    v3.close().await;
    eventually("closing to leave control with nobody", WAIT, || async {
        app.get_session(&s3)
            .await
            .map(|i| i.control.phase == Phase::Disconnected && i.control.holder.is_none())
            .unwrap_or(false)
    })
    .await;
}
