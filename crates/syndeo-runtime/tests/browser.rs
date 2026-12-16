//! Real-browser acceptance requirements, independent of the engine.
//!
//! The same continuous demonstration and fault tests apply to whichever
//! browser backend is eventually permitted (ADR 0005). They select it by name
//! with `SYNDEO_BROWSER_ENGINE`, which must be an engine the runtime binary
//! serves and never `mock`: the mock is not a browser, and nothing it does
//! counts as browser evidence.
//!
//! No permitted backend exists yet, so these are ignored by default and are
//! **blocked**, not passed. Run with `--ignored` and no engine, they fail.
//!
//! A backend must run each session in its own process group; the runtime
//! records it in the session directory as `engine.pgid`, which is how these
//! tests see a session's processes without knowing the engine.

mod support;

use base64::Engine as _;
use futures::StreamExt;
use serde_json::json;
use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use support::fixture::{self, Fixture};
use support::*;
use syndeo_runtime_client::{Client, ClientError};
use syndeo_runtime_core::control::Phase;
use syndeo_runtime_core::error::ErrorCode;
use syndeo_runtime_core::ids::{ActorId, SessionId};
use syndeo_runtime_core::model::*;

const SECRET: &str = "SYNTH-SECRET-7f3a9c";
const IGNORE: &str = "blocked: no permitted browser backend (ADR 0005); set SYNDEO_BROWSER_ENGINE";

/// The real engine under test. Fails, never skips, when none is named, and
/// refuses the mock.
fn engine() -> String {
    let name = std::env::var("SYNDEO_BROWSER_ENGINE").expect(
        "SYNDEO_BROWSER_ENGINE must name a real browser engine; none is permitted yet (ADR 0005)",
    );
    assert_ne!(name, "mock", "the mock is not a browser");
    name
}

fn code<T: std::fmt::Debug>(r: Result<T, ClientError>) -> ErrorCode {
    match r {
        Err(e) => e.code().unwrap_or_else(|| panic!("not an API error: {e}")),
        Ok(v) => panic!("expected an error, got {v:?}"),
    }
}

struct World {
    server: Server,
    site: Fixture,
    blocked: Fixture,
}

async fn world() -> World {
    let engine = engine();
    // The blocked site exists and is reachable at the address level (the
    // operator allowed it), so only the session's origin policy stops it.
    let blocked = fixture::start("http://127.0.0.1:9").await;
    let site = fixture::start(&blocked.origin()).await;
    let allow: Vec<SocketAddr> = vec![site.addr, blocked.addr];
    let server = Server::start(&engine, allow);
    World {
        server,
        site,
        blocked,
    }
}

async fn session(w: &World, profile: ProfileKind) -> SessionId {
    w.server
        .a
        .app
        .create_session(&CreateSession {
            profile,
            viewport: Viewport::default(),
            network: NetworkPolicy {
                allow_origins: vec![w.site.origin()],
                deny_origins: vec![],
                downloads: false,
            },
            label: None,
            locale: Some("en-US".into()),
            idle_timeout_s: None,
            open: true,
        })
        .await
        .unwrap()
        .id
}

async fn field(c: &Client, s: &SessionId, label: &str) -> FieldInfo {
    let fields = c.fields(s).await.unwrap().fields;
    fields
        .iter()
        .find(|f| {
            f.label
                .as_deref()
                .map(|l| l.contains(label))
                .unwrap_or(false)
        })
        .cloned()
        .unwrap_or_else(|| panic!("no field {label} in {fields:?}"))
}

/// The session's process group, as the runtime recorded it.
fn process_group(server: &Server, s: &SessionId) -> Option<i32> {
    std::fs::read_to_string(
        server
            .state_dir()
            .join("sessions")
            .join(s.as_str())
            .join("engine.pgid"),
    )
    .ok()?
    .trim()
    .parse()
    .ok()
}

/// The live processes of a process group, from `/proc`.
fn members(pgid: i32) -> Vec<i32> {
    syndeo_runtime::procs::group_members(pgid)
}

/// The continuous demonstration: one session, one browser, start to finish.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "blocked: no permitted browser backend (ADR 0005); set SYNDEO_BROWSER_ENGINE"]
async fn the_continuous_demonstration() {
    let _ = IGNORE;
    let w = world().await;
    let app = &w.server.a.app;
    let t0 = Instant::now();
    let s = session(&w, ProfileKind::Ephemeral).await;
    let info = app.get_session(&s).await.unwrap();
    // 01: a real browser, started without anyone present, its web-content
    // sandbox verified from /proc (`procs::verify_sandbox`).
    assert_eq!(info.engine.name, engine());
    assert!(info.engine.sandboxed, "web-content sandbox verified");
    assert_eq!(info.lifecycle, Lifecycle::Running);
    eprintln!("ledger 01/02: session {s} running in {:?}", t0.elapsed());

    let agent = w
        .server
        .actor(
            ActorKind::Agent,
            "act_agent1",
            AGENT_SCOPES,
            Some(vec![s.clone()]),
        )
        .await;
    let human = w
        .server
        .actor(
            ActorKind::Human,
            "act_person1",
            HUMAN_SCOPES,
            Some(vec![s.clone()]),
        )
        .await;
    let agent_id = ActorId::parse("act_agent1").unwrap();
    let epoch = app.assign(&s, &agent_id).await.unwrap().control.epoch;

    // 03: navigate the synthetic site.
    let nav = agent
        .navigate(&s, epoch, &w.site.url("/form"))
        .await
        .unwrap();
    assert_eq!(nav.state.origin.as_deref(), Some(w.site.origin().as_str()));
    assert_eq!(nav.state.title, "Synthetic intake form");

    // 04/05: populate permitted fields and read the live values back.
    let name = field(&agent, &s, "Full name").await;
    agent
        .type_text(&s, epoch, &name.element, "Ada Lovelace", false)
        .await
        .unwrap();
    let email = field(&agent, &s, "Email").await;
    agent
        .type_text(&s, epoch, &email.element, "ada@example.test", false)
        .await
        .unwrap();
    assert_eq!(
        agent.read_field(&s, &name.element).await.unwrap().value,
        FieldValue::Text("Ada Lovelace".into())
    );
    assert!(
        agent
            .verify_field(
                &s,
                &email.element,
                FieldValue::Text("ada@example.test".into())
            )
            .await
            .unwrap()
            .matches
    );
    assert!(
        !agent
            .verify_field(
                &s,
                &email.element,
                FieldValue::Text("other@example.test".into())
            )
            .await
            .unwrap()
            .matches
    );

    // 23: the policy holds for the agent.
    assert_eq!(
        code(agent.navigate(&s, epoch, &w.blocked.url("/x")).await),
        ErrorCode::DestinationRefused
    );

    // 06: the person watches the real browser: JPEG frames from the screencast.
    let agent_ticket = agent.start_stream(&s, 5).await.unwrap();
    let mut agent_events = Box::pin(agent.events(&agent_ticket.events_path).await.unwrap());
    let ticket = human.start_stream(&s, 10).await.unwrap();
    let mut events = Box::pin(human.events(&ticket.events_path).await.unwrap());
    let frame = loop {
        match tokio::time::timeout(Duration::from_secs(20), events.next())
            .await
            .expect("a frame")
            .unwrap()
            .unwrap()
        {
            StreamMessage::Frame {
                data,
                width,
                height,
                ..
            } => break (data, width, height),
            _ => continue,
        }
    };
    let jpeg = base64::engine::general_purpose::STANDARD
        .decode(frame.0)
        .unwrap();
    assert_eq!(&jpeg[..2], &[0xFF, 0xD8], "a JPEG from the live browser");
    assert!(frame.1 > 0 && frame.2 > 0);

    // 07/08: the person takes control; the agent is fenced off.
    let taken = human
        .request_control(&s, RequestControl::Take { private: false })
        .await
        .unwrap();
    assert_eq!(taken.control.phase, Phase::HumanControlled);
    assert_eq!(
        code(agent.type_text(&s, epoch, &name.element, "x", false).await),
        ErrorCode::StaleEpoch
    );
    assert_eq!(
        code(
            agent
                .type_text(&s, taken.control.epoch, &name.element, "x", false)
                .await
        ),
        ErrorCode::NotController
    );
    assert_eq!(
        code(
            agent
                .navigate(&s, taken.control.epoch, &w.site.url("/form"))
                .await
        ),
        ErrorCode::NotController
    );

    // 23: and holds for the person.
    assert_eq!(
        code(
            human
                .navigate(&s, taken.control.epoch, &w.blocked.url("/x"))
                .await
        ),
        ErrorCode::DestinationRefused
    );

    // 09: private input. The agent's stream ends before the acknowledgement;
    // the person types a synthetic secret; every agent and application view
    // is refused.
    let private = human.enter_private(&s).await.unwrap();
    let mut agent_revoked = false;
    while let Ok(Some(ev)) = tokio::time::timeout(Duration::from_secs(5), agent_events.next()).await
    {
        if let Ok(StreamMessage::Revoked { .. }) = ev {
            agent_revoked = true;
            break;
        }
    }
    assert!(agent_revoked);
    let pass = field(&human, &s, "Passphrase").await;
    let e = private.control.epoch;
    human
        .call(
            "focus",
            &[("session", s.as_str())],
            Some(json!({"epoch": e, "element": pass.element})),
            None,
        )
        .await
        .unwrap();
    human
        .keyboard(
            &s,
            e,
            1,
            vec![KeyEvent::Text {
                text: SECRET.into(),
            }],
        )
        .await
        .unwrap();
    for c in [
        code(agent.page_state(&s).await),
        code(agent.observe(&s).await),
        code(agent.fields(&s).await),
        code(agent.text(&s).await),
        code(agent.read_field(&s, &pass.element).await),
        code(
            agent
                .call(
                    "capture_view",
                    &[("session", s.as_str())],
                    Some(json!({})),
                    None,
                )
                .await,
        ),
        code(agent.start_stream(&s, 5).await),
        code(app.page_state(&s).await),
    ] {
        assert_eq!(c, ErrorCode::ObservationRevoked);
    }
    // The person sees their own input in the real page.
    let seen = human.read_field(&s, &pass.element).await.unwrap();
    assert_eq!(
        seen.value,
        FieldValue::Redacted {
            length: SECRET.len() as u32
        },
        "even to the person's API view, a password is redacted"
    );
    assert!(
        human
            .verify_field(&s, &pass.element, FieldValue::Text(SECRET.into()))
            .await
            .unwrap()
            .matches
    );

    // 10: explicit return of control.
    human.exit_private(&s).await.unwrap();
    assert_eq!(
        code(agent.page_state(&s).await),
        ErrorCode::ObservationRevoked,
        "not until the person allows it"
    );
    human
        .transfer_control(
            &s,
            TransferControl::Offer {
                agent: agent_id.clone(),
            },
        )
        .await
        .unwrap();

    // 11: the agent verifies the state before resuming.
    let state = agent.page_state(&s).await.unwrap();
    assert_eq!(state.origin.as_deref(), Some(w.site.origin().as_str()));
    assert_eq!(state.control.phase, Phase::ResumeRequested);
    assert_eq!(
        agent.read_field(&s, &name.element).await.unwrap().value,
        FieldValue::Text("Ada Lovelace".into())
    );
    assert_eq!(
        agent.read_field(&s, &pass.element).await.unwrap().value,
        FieldValue::Redacted {
            length: SECRET.len() as u32
        }
    );
    let accepted = agent
        .transfer_control(
            &s,
            TransferControl::Accept {
                epoch: state.control.epoch,
            },
        )
        .await
        .unwrap();
    let epoch = accepted.control.epoch;

    // Permitted continuation.
    let plan = field(&agent, &s, "Plan").await;
    agent
        .select(&s, epoch, &plan.element, OptionChoice::Value("pro".into()))
        .await
        .unwrap();
    assert_eq!(
        agent.read_field(&s, &plan.element).await.unwrap().value,
        FieldValue::Selected(vec!["pro".into()])
    );
    let consent = field(&agent, &s, "I agree").await;
    agent.check(&s, epoch, &consent.element).await.unwrap();
    assert_eq!(
        agent.read_field(&s, &consent.element).await.unwrap().value,
        FieldValue::Checked(true)
    );

    // 23: and holds for the agent after the transfers.
    assert_eq!(
        code(agent.navigate(&s, epoch, &w.blocked.url("/x")).await),
        ErrorCode::DestinationRefused
    );

    let submit = agent
        .find(&s, Locator::Role("button".into(), Some("Submit".into())))
        .await
        .unwrap();
    agent
        .click(&s, epoch, &submit.elements[0].element)
        .await
        .unwrap();
    agent
        .call(
            "wait_for_condition",
            &[("session", s.as_str())],
            Some(json!({"condition": {"until": "text", "contains": "Received"}})),
            None,
        )
        .await
        .unwrap();
    let text = agent.text(&s).await.unwrap().text;
    assert!(text.contains("name=Ada Lovelace"), "{text}");
    assert!(text.contains("plan=pro"));
    assert!(text.contains("consent=yes"));
    assert!(text.contains(&format!("passphrase length={}", SECRET.len())));
    assert!(!text.contains(SECRET));
    let subs = w.site.submissions.lock().unwrap().clone();
    assert_eq!(subs.len(), 1);
    assert!(
        subs[0].contains(&("passphrase".into(), SECRET.into())),
        "the site received the person's input"
    );
    assert!(!w.server.audit_log().contains(SECRET));
    assert!(!w.server.audit_log().contains("Ada Lovelace"));
    eprintln!("continuous demonstration complete in {:?}", t0.elapsed());
}

/// 13/14 on a real page: cancellation lands between keystrokes.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "blocked: no permitted browser backend (ADR 0005); set SYNDEO_BROWSER_ENGINE"]
async fn cancellation_stops_typing_between_keystrokes() {
    let w = world().await;
    let app = &w.server.a.app;
    let s = session(&w, ProfileKind::Ephemeral).await;
    let agent = w
        .server
        .actor(ActorKind::Agent, "act_agent1", AGENT_SCOPES, None)
        .await;
    let epoch = app
        .assign(&s, &ActorId::parse("act_agent1").unwrap())
        .await
        .unwrap()
        .control
        .epoch;
    agent
        .navigate(&s, epoch, &w.site.url("/form"))
        .await
        .unwrap();
    let name = field(&agent, &s, "Full name").await;
    let long = "a".repeat(3000);
    let typing = {
        let (agent, s, el) = (agent.clone(), s.clone(), name.element.clone());
        tokio::spawn(async move { agent.type_text(&s, epoch, &el, &long, false).await })
    };
    tokio::time::sleep(Duration::from_millis(300)).await;
    app.pause(&s).await.unwrap();
    let err = match typing.await.unwrap() {
        Err(ClientError::Api(e)) => e,
        other => panic!("typing was not stopped: {other:?}"),
    };
    assert!(
        matches!(err.code, ErrorCode::StaleEpoch | ErrorCode::NotController),
        "{err:?}"
    );
    let done = err.detail["steps_done"]
        .as_u64()
        .expect("partial progress reported");
    assert!(done > 0 && done < 3000, "{done}");
    // The page holds exactly what was delivered before the fence closed.
    let value = app.read_field(&s, &name.element).await.unwrap().value;
    assert_eq!(value, FieldValue::Text("a".repeat(done as usize)));
    // And nothing more arrives.
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(
        app.read_field(&s, &name.element).await.unwrap().value,
        FieldValue::Text("a".repeat(done as usize))
    );
}

/// 15: two sessions, two browsers, no shared cookies or storage.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "blocked: no permitted browser backend (ADR 0005); set SYNDEO_BROWSER_ENGINE"]
async fn sessions_do_not_share_browser_data() {
    let w = world().await;
    let app = &w.server.a.app;
    let one = session(&w, ProfileKind::Ephemeral).await;
    let two = session(&w, ProfileKind::Ephemeral).await;
    let agent = w
        .server
        .actor(ActorKind::Agent, "act_agent1", AGENT_SCOPES, None)
        .await;
    let id = ActorId::parse("act_agent1").unwrap();
    let e1 = app.assign(&one, &id).await.unwrap().control.epoch;
    let e2 = app.assign(&two, &id).await.unwrap().control.epoch;
    agent
        .navigate(&one, e1, &w.site.url("/storage/set?v=alpha"))
        .await
        .unwrap();
    agent
        .navigate(&one, e1, &w.site.url("/storage/get"))
        .await
        .unwrap();
    agent
        .navigate(&two, e2, &w.site.url("/storage/get"))
        .await
        .unwrap();
    let t1 = agent.text(&one).await.unwrap().text;
    let t2 = agent.text(&two).await.unwrap().text;
    assert!(
        t1.contains("cookie=[sid=alpha]") && t1.contains("local=[alpha]"),
        "{t1}"
    );
    assert!(t2.contains("cookie=[]") && t2.contains("local=[]"), "{t2}");
    // Separate process groups and private profile directories.
    let (g1, g2) = (
        process_group(&w.server, &one).expect("a process group"),
        process_group(&w.server, &two).expect("a process group"),
    );
    assert_ne!(g1, g2);
    let (b1, b2) = (members(g1), members(g2));
    assert!(!b1.is_empty() && !b2.is_empty());
    assert!(b1.iter().all(|p| !b2.contains(p)));
    let p1 = w
        .server
        .state_dir()
        .join("sessions")
        .join(one.as_str())
        .join("profile");
    let p2 = w
        .server
        .state_dir()
        .join("sessions")
        .join(two.as_str())
        .join("profile");
    use std::os::unix::fs::PermissionsExt;
    for p in [&p1, &p2] {
        assert_eq!(
            std::fs::metadata(p).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }
}

/// 16: the browser is killed; the runtime notices, pauses control, restarts.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "blocked: no permitted browser backend (ADR 0005); set SYNDEO_BROWSER_ENGINE"]
async fn a_browser_crash_is_detected_and_handled() {
    let w = world().await;
    let app = &w.server.a.app;
    let s = session(&w, ProfileKind::Ephemeral).await;
    let agent = w
        .server
        .actor(ActorKind::Agent, "act_agent1", AGENT_SCOPES, None)
        .await;
    let epoch = app
        .assign(&s, &ActorId::parse("act_agent1").unwrap())
        .await
        .unwrap()
        .control
        .epoch;
    agent
        .navigate(&s, epoch, &w.site.url("/form"))
        .await
        .unwrap();
    // Kill the group's leader, the engine's main process, without warning.
    let main = process_group(&w.server, &s).expect("a process group");
    assert!(members(main).contains(&main), "the leader is alive");
    unsafe {
        libc::kill(main, libc::SIGKILL);
    }
    eventually("a restarted browser", Duration::from_secs(60), || async {
        app.get_session(&s)
            .await
            .map(|i| i.restarts == 1 && i.lifecycle == Lifecycle::Running)
            .unwrap_or(false)
    })
    .await;
    let info = app.get_session(&s).await.unwrap();
    assert_eq!(info.control.phase, Phase::Paused, "no automatic resumption");
    assert!(info.control.epoch > epoch);
    assert_eq!(
        code(agent.navigate(&s, epoch, &w.site.url("/form")).await),
        ErrorCode::StaleEpoch
    );
    assert_ne!(
        process_group(&w.server, &s),
        Some(main),
        "a new process group"
    );
    assert!(members(main).is_empty(), "the old process group is gone");
    let state = app.page_state(&s).await.unwrap();
    assert_eq!(
        state.url.as_deref(),
        Some("about:blank"),
        "nothing is reloaded or resubmitted on its own"
    );
}

/// 17: freeze and thaw; hibernate and resume; restart the runtime and restore.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "blocked: no permitted browser backend (ADR 0005); set SYNDEO_BROWSER_ENGINE"]
async fn suspension_and_restoration_keep_the_session() {
    let mut w = world().await;
    let s = session(&w, ProfileKind::Persistent).await;
    let agent = w
        .server
        .actor(ActorKind::Agent, "act_agent1", AGENT_SCOPES, None)
        .await;
    let app = w.server.a.app.clone();
    let id = ActorId::parse("act_agent1").unwrap();
    let epoch = app.assign(&s, &id).await.unwrap().control.epoch;
    agent
        .navigate(&s, epoch, &w.site.url("/storage/set?v=kept"))
        .await
        .unwrap();
    agent
        .navigate(&s, epoch, &w.site.url("/storage/get"))
        .await
        .unwrap();

    let frozen: SessionInfo = app
        .call(
            "suspend_session",
            &[("session", s.as_str())],
            Some(json!({"mode": "freeze"})),
            None,
        )
        .await
        .unwrap()
        .into()
        .unwrap();
    assert_eq!(frozen.lifecycle, Lifecycle::Frozen);
    assert_eq!(
        code(app.page_state(&s).await),
        ErrorCode::SessionUnavailable
    );
    let resumed: SessionInfo = app
        .call("resume_session", &[("session", s.as_str())], None, None)
        .await
        .unwrap()
        .into()
        .unwrap();
    assert_eq!(resumed.lifecycle, Lifecycle::Running);
    assert!(app.text(&s).await.unwrap().text.contains("local=[kept]"));

    let before = process_group(&w.server, &s).expect("a process group");
    let hib: SessionInfo = app
        .call(
            "suspend_session",
            &[("session", s.as_str())],
            Some(json!({"mode": "hibernate"})),
            None,
        )
        .await
        .unwrap()
        .into()
        .unwrap();
    assert_eq!(hib.lifecycle, Lifecycle::Hibernated);
    assert!(
        members(before).is_empty() && process_group(&w.server, &s).is_none(),
        "no browser process while hibernated"
    );
    app.call("resume_session", &[("session", s.as_str())], None, None)
        .await
        .unwrap();
    let text = app.text(&s).await.unwrap().text;
    assert!(
        text.contains("cookie=[sid=kept]") && text.contains("local=[kept]"),
        "{text}"
    );

    w.server.restart();
    let app = w.server.a.app.clone();
    let info = app.get_session(&s).await.unwrap();
    assert_eq!(info.lifecycle, Lifecycle::Closed);
    assert_eq!(info.control.phase, Phase::Paused);
    app.call("restore_session", &[("session", s.as_str())], None, None)
        .await
        .unwrap();
    let text = app.text(&s).await.unwrap().text;
    assert!(
        text.contains("cookie=[sid=kept]") && text.contains("local=[kept]"),
        "{text}"
    );
    assert_eq!(
        app.get_session(&s).await.unwrap().control.phase,
        Phase::Paused
    );
}

/// 18: deletion stops the browser and removes the profile.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "blocked: no permitted browser backend (ADR 0005); set SYNDEO_BROWSER_ENGINE"]
async fn deletion_removes_the_browser_and_its_profile() {
    let w = world().await;
    let s = session(&w, ProfileKind::Persistent).await;
    let dir = w.server.state_dir().join("sessions").join(s.as_str());
    let group = process_group(&w.server, &s).expect("a process group");
    assert!(!members(group).is_empty());
    let report = w.server.a.app.delete_session(&s).await.unwrap();
    assert!(report.profile_removed);
    assert!(!dir.exists());
    eventually(
        "the browser processes to exit",
        Duration::from_secs(10),
        || async { members(group).is_empty() },
    )
    .await;
}

/// 19: per-session resources are measured from /proc, over the session's
/// process group.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "blocked: no permitted browser backend (ADR 0005); set SYNDEO_BROWSER_ENGINE"]
async fn resources_are_measured_per_session() {
    let w = world().await;
    let s = session(&w, ProfileKind::Ephemeral).await;
    let usage: ResourceUsage = w
        .server
        .a
        .app
        .call("get_resource_usage", &[], None, None)
        .await
        .unwrap()
        .into()
        .unwrap();
    let mine = usage.sessions.iter().find(|u| u.session == s).unwrap();
    let group = process_group(&w.server, &s).expect("a process group");
    assert_eq!(mine.processes as usize, members(group).len(), "{mine:?}");
    assert!(mine.pss_kib.unwrap_or(0) > 0, "{mine:?}");
    assert!(mine.rss_kib >= mine.pss_kib.unwrap_or(0));
    assert!(usage.host_memory_available_kib.is_some());
}

/// 23: a navigation the page starts itself, to an origin outside the
/// policy, is stopped at the proxy: the blocked site receives nothing and the
/// page does not end up on that origin.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "blocked: no permitted browser backend (ADR 0005); set SYNDEO_BROWSER_ENGINE"]
async fn page_initiated_navigation_to_a_blocked_origin_is_stopped() {
    let w = world().await;
    let app = &w.server.a.app;
    let s = session(&w, ProfileKind::Ephemeral).await;
    let agent = w
        .server
        .actor(ActorKind::Agent, "act_agent1", AGENT_SCOPES, None)
        .await;
    let epoch = app
        .assign(&s, &ActorId::parse("act_agent1").unwrap())
        .await
        .unwrap()
        .control
        .epoch;
    agent
        .navigate(&s, epoch, &w.site.url("/form"))
        .await
        .unwrap();
    let before = w.blocked.hits.load(Ordering::SeqCst);
    let leave = agent
        .find(&s, Locator::Text("Leave for another site".into()))
        .await
        .unwrap();
    let _ = agent.click(&s, epoch, &leave.elements[0].element).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(
        w.blocked.hits.load(Ordering::SeqCst),
        before,
        "the blocked site saw no request"
    );
    let after = agent.page_state(&s).await.unwrap();
    assert_ne!(
        after.origin.as_deref(),
        Some(w.blocked.origin().as_str()),
        "{after:?}"
    );
}

/// A covered element is not clicked through its cover.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "blocked: no permitted browser backend (ADR 0005); set SYNDEO_BROWSER_ENGINE"]
async fn a_covered_element_is_not_clicked() {
    let w = world().await;
    let app = &w.server.a.app;
    let s = session(&w, ProfileKind::Ephemeral).await;
    let agent = w
        .server
        .actor(ActorKind::Agent, "act_agent1", AGENT_SCOPES, None)
        .await;
    let epoch = app
        .assign(&s, &ActorId::parse("act_agent1").unwrap())
        .await
        .unwrap()
        .control
        .epoch;
    agent
        .navigate(&s, epoch, &w.site.url("/overlay"))
        .await
        .unwrap();
    let under = agent
        .find(&s, Locator::Role("button".into(), Some("Under".into())))
        .await
        .unwrap();
    assert_eq!(
        code(agent.click(&s, epoch, &under.elements[0].element).await),
        ErrorCode::ActionFailed
    );
}
