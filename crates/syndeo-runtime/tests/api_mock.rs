//! API contract tests with the deterministic mock engine.
//!
//! These run the real runtime binary as a separate process over TLS and drive
//! it with the Rust client, as an external application would. The engine is
//! the mock: these tests establish the API, control, fencing, private-mode,
//! idempotency, tenancy, persistence and deletion behaviour of the runtime,
//! and nothing about a browser. The same flow against a real browser is in
//! `browser.rs`, which needs a permitted engine.

mod support;

use futures::StreamExt;
use serde_json::json;
use std::time::Duration;
use support::*;
use syndeo_runtime_client::{Client, ClientError};
use syndeo_runtime_core::control::Phase;
use syndeo_runtime_core::error::ErrorCode;
use syndeo_runtime_core::ids::{ActorId, SessionId};
use syndeo_runtime_core::model::*;

const SECRET: &str = "SYNTH-SECRET-7f3a9c";

fn code<T: std::fmt::Debug>(r: Result<T, ClientError>) -> ErrorCode {
    match r {
        Err(e) => e.code().unwrap_or_else(|| panic!("not an API error: {e}")),
        Ok(v) => panic!("expected an error, got {v:?}"),
    }
}

async fn new_session(app: &Client, profile: ProfileKind) -> SessionId {
    app.create_session(&CreateSession {
        profile,
        viewport: Viewport::default(),
        network: NetworkPolicy {
            allow_origins: vec!["https://forms.example".into()],
            deny_origins: vec![],
            downloads: false,
        },
        label: Some("contract test".into()),
        locale: None,
        idle_timeout_s: None,
        open: true,
    })
    .await
    .unwrap()
    .id
}

async fn field(c: &Client, s: &SessionId, label: &str) -> FieldInfo {
    c.fields(s)
        .await
        .unwrap()
        .fields
        .into_iter()
        .find(|f| f.label.as_deref() == Some(label))
        .unwrap()
}

fn contains_secret(v: &impl serde::Serialize) -> bool {
    serde_json::to_string(v).unwrap().contains(SECRET)
}

/// The whole flow, end to end, on the mock engine.
#[tokio::test(flavor = "multi_thread")]
async fn the_demonstration_flow_holds_its_rules() {
    let server = Server::start("mock", vec![]);
    let app = &server.a.app;
    let s = new_session(app, ProfileKind::Ephemeral).await;
    let agent = server
        .actor(
            ActorKind::Agent,
            "act_agent1",
            AGENT_SCOPES,
            Some(vec![s.clone()]),
        )
        .await;
    let human = server
        .actor(
            ActorKind::Human,
            "act_person1",
            HUMAN_SCOPES,
            Some(vec![s.clone()]),
        )
        .await;
    let agent_id = ActorId::parse("act_agent1").unwrap();

    // Nobody drives until the application assigns the agent.
    let e0 = app.get_session(&s).await.unwrap().control.epoch;
    assert_eq!(
        code(agent.navigate(&s, e0, "https://forms.example/form").await),
        ErrorCode::NotController
    );
    let epoch = app.assign(&s, &agent_id).await.unwrap().control.epoch;

    // The agent fills and verifies a field.
    agent
        .navigate(&s, epoch, "https://forms.example/form")
        .await
        .unwrap();
    let name = field(&agent, &s, "Full name").await;
    agent
        .type_text(&s, epoch, &name.element, "Ada Lovelace", false)
        .await
        .unwrap();
    let read = agent.read_field(&s, &name.element).await.unwrap();
    assert_eq!(read.value, FieldValue::Text("Ada Lovelace".into()));
    assert!(
        agent
            .verify_field(&s, &name.element, FieldValue::Text("Ada Lovelace".into()))
            .await
            .unwrap()
            .matches
    );

    // The agent watches; so does the person.
    let agent_ticket = agent.start_stream(&s, 10).await.unwrap();
    let mut agent_events = Box::pin(agent.events(&agent_ticket.events_path).await.unwrap());
    let human_ticket = human.start_stream(&s, 10).await.unwrap();
    let mut human_events = Box::pin(human.events(&human_ticket.events_path).await.unwrap());
    let mut saw_frame = false;
    for _ in 0..10 {
        if let Some(Ok(StreamMessage::Frame { .. })) = human_events.next().await {
            saw_frame = true;
            break;
        }
    }
    assert!(saw_frame, "the person sees frames");

    // The person takes over. The agent's next command is stale; with the new
    // epoch it is still not the controller.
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
        code(app.assign(&s, &agent_id).await),
        ErrorCode::ControlConflict,
        "the application cannot preempt a person"
    );

    // Private mode: the agent's stream is closed before the acknowledgement,
    // and every agent and application observation is refused.
    let private = human.enter_private(&s).await.unwrap();
    assert!(private.control.private);
    let mut revoked = false;
    while let Ok(Some(ev)) = tokio::time::timeout(Duration::from_secs(5), agent_events.next()).await
    {
        match ev.unwrap() {
            StreamMessage::Revoked { .. } => {
                revoked = true;
                break;
            }
            StreamMessage::Frame { .. } | StreamMessage::Control { .. } => continue,
            StreamMessage::Ended => break,
        }
    }
    assert!(revoked, "the agent's stream was revoked");
    assert!(
        tokio::time::timeout(Duration::from_secs(2), agent_events.next())
            .await
            .map(|e| e.is_none())
            .unwrap_or(true),
        "and then ended"
    );

    // The person types a synthetic secret, privately.
    let pass = field(&human, &s, "Passphrase").await;
    let e = human.get_session(&s).await.unwrap().control.epoch;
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

    // An adversarial agent tries every way to look.
    let attempts: Vec<ErrorCode> = vec![
        code(agent.page_state(&s).await),
        code(agent.observe(&s).await),
        code(agent.fields(&s).await),
        code(agent.text(&s).await),
        code(agent.read_field(&s, &pass.element).await),
        code(
            agent
                .verify_field(&s, &pass.element, FieldValue::Text(SECRET.into()))
                .await,
        ),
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
        code(agent.start_stream(&s, 10).await),
        code(app.page_state(&s).await),
        code(app.text(&s).await),
    ];
    assert!(
        attempts.iter().all(|c| *c == ErrorCode::ObservationRevoked),
        "{attempts:?}"
    );

    // Leaving private mode does not let the agent look again by itself.
    human.exit_private(&s).await.unwrap();
    assert_eq!(
        code(agent.page_state(&s).await),
        ErrorCode::ObservationRevoked
    );

    // The person returns control explicitly; the agent verifies the page and
    // accepts at the epoch it verified.
    let offered = human
        .transfer_control(
            &s,
            TransferControl::Offer {
                agent: agent_id.clone(),
            },
        )
        .await
        .unwrap();
    assert_eq!(offered.control.phase, Phase::ResumeRequested);
    let state = agent.page_state(&s).await.unwrap();
    assert_eq!(state.origin.as_deref(), Some("https://forms.example"));
    assert!(!contains_secret(&state));
    let pass_now = agent.read_field(&s, &pass.element).await.unwrap();
    assert_eq!(
        pass_now.value,
        FieldValue::Redacted {
            length: SECRET.len() as u32
        },
        "a password is never shown"
    );
    // A stale verification is refused.
    assert_eq!(
        code(
            agent
                .transfer_control(&s, TransferControl::Accept { epoch })
                .await
        ),
        ErrorCode::StaleEpoch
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
    assert_eq!(accepted.control.phase, Phase::AgentControlled);

    // The agent continues: plan, consent, submit.
    let epoch = accepted.control.epoch;
    let plan = field(&agent, &s, "Plan").await;
    agent
        .select(&s, epoch, &plan.element, OptionChoice::Value("pro".into()))
        .await
        .unwrap();
    let consent = field(&agent, &s, "I agree").await;
    agent.check(&s, epoch, &consent.element).await.unwrap();
    let submit = agent
        .find(&s, Locator::Role("button".into(), Some("Submit".into())))
        .await
        .unwrap();
    // A reference from before the person's input is still current: same
    // document. One from an earlier document is not (checked below).
    agent
        .click(&s, epoch, &submit.elements[0].element)
        .await
        .unwrap();
    let text = agent.text(&s).await.unwrap();
    assert!(text.text.contains("name=Ada Lovelace"));
    assert!(text.text.contains("plan=pro"));
    assert!(text
        .text
        .contains(&format!("passphrase length={}", SECRET.len())));
    assert!(!text.text.contains(SECRET));
    assert_eq!(
        code(agent.type_text(&s, epoch, &name.element, "x", false).await),
        ErrorCode::StaleElementReference,
        "a reference from the previous document is refused"
    );

    // The secret is nowhere in the audit log.
    let audit = server.audit_log();
    assert!(!audit.is_empty());
    assert!(!audit.contains(SECRET));
    assert!(!audit.contains("Ada Lovelace"), "typed text is not audited");
}

#[tokio::test(flavor = "multi_thread")]
async fn sessions_are_invisible_across_tenants() {
    let server = Server::start("mock", vec![]);
    let s = new_session(&server.a.app, ProfileKind::Ephemeral).await;
    assert_eq!(
        code(server.b.app.get_session(&s).await),
        ErrorCode::NotFound
    );
    assert_eq!(code(server.b.app.page_state(&s).await), ErrorCode::NotFound);
    assert_eq!(
        code(server.b.app.delete_session(&s).await),
        ErrorCode::NotFound
    );
    let listed = server
        .b
        .app
        .call("list_sessions", &[], None, None)
        .await
        .unwrap()
        .into::<SessionList>()
        .unwrap();
    assert!(listed.sessions.is_empty());
    // An actor token restricted to one session cannot reach another of the
    // same tenant.
    let other = new_session(&server.a.app, ProfileKind::Ephemeral).await;
    let agent = server
        .actor(
            ActorKind::Agent,
            "act_a",
            AGENT_SCOPES,
            Some(vec![s.clone()]),
        )
        .await;
    assert_eq!(code(agent.get_session(&other).await), ErrorCode::NotFound);
    // Agents cannot create, delete or mint.
    assert_eq!(code(agent.delete_session(&s).await), ErrorCode::Forbidden);
    assert_eq!(
        code(
            agent
                .issue_actor_token(&IssueActorToken {
                    kind: ActorKind::Human,
                    actor: ActorId::parse("act_fake").unwrap(),
                    scopes: vec![],
                    sessions: None,
                    ttl_s: 60
                })
                .await
        ),
        ErrorCode::Forbidden
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn consequential_requests_are_idempotent() {
    let server = Server::start("mock", vec![]);
    let app = &server.a.app;
    let s = new_session(app, ProfileKind::Ephemeral).await;
    let agent = server
        .actor(ActorKind::Agent, "act_agent1", AGENT_SCOPES, None)
        .await;
    let epoch = app
        .assign(&s, &ActorId::parse("act_agent1").unwrap())
        .await
        .unwrap()
        .control
        .epoch;
    let body = json!({"epoch": epoch, "url": "https://forms.example/form"});
    let first = agent
        .call(
            "navigate",
            &[("session", s.as_str())],
            Some(body.clone()),
            Some("nav-key-0001"),
        )
        .await
        .unwrap();
    let again = agent
        .call(
            "navigate",
            &[("session", s.as_str())],
            Some(body.clone()),
            Some("nav-key-0001"),
        )
        .await
        .unwrap();
    assert_eq!(first.body, again.body, "replayed, not re-executed");
    let rev = agent.page_state(&s).await.unwrap().revision;
    assert_eq!(
        rev,
        first.into::<NavigationResult>().unwrap().state.revision,
        "one navigation happened"
    );
    let other = json!({"epoch": epoch, "url": "https://forms.example/other"});
    assert_eq!(
        code(
            agent
                .call(
                    "navigate",
                    &[("session", s.as_str())],
                    Some(other),
                    Some("nav-key-0001")
                )
                .await
        ),
        ErrorCode::IdempotencyKeyReused
    );
    assert_eq!(
        code(
            agent
                .raw(
                    "POST",
                    &format!("/v1/sessions/{s}/navigate"),
                    Some(body),
                    None
                )
                .await
        ),
        ErrorCode::IdempotencyKeyRequired
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn cancellation_and_revocation_stop_the_agent() {
    let server = Server::start("mock", vec![]);
    let app = &server.a.app;
    let s = new_session(app, ProfileKind::Ephemeral).await;
    let agent = server
        .actor(ActorKind::Agent, "act_agent1", AGENT_SCOPES, None)
        .await;
    let id = ActorId::parse("act_agent1").unwrap();
    let epoch = app.assign(&s, &id).await.unwrap().control.epoch;
    agent
        .navigate(&s, epoch, "https://forms.example/form")
        .await
        .unwrap();
    // The application cancels the agent's work: every command it had decided
    // on is now stale.
    let paused = app.pause(&s).await.unwrap();
    assert_eq!(paused.control.phase, Phase::Paused);
    let name = field(&agent, &s, "Full name").await;
    assert_eq!(
        code(
            agent
                .type_text(&s, epoch, &name.element, "late", false)
                .await
        ),
        ErrorCode::StaleEpoch
    );
    assert_eq!(
        code(
            agent
                .type_text(&s, paused.control.epoch, &name.element, "late", false)
                .await
        ),
        ErrorCode::NotController
    );
    // The agent cannot give itself control back.
    assert_eq!(code(agent.assign(&s, &id).await), ErrorCode::Forbidden);
    // Revoking the agent's tokens ends its access outright.
    let epoch = app
        .call("resume_execution", &[("session", s.as_str())], None, None)
        .await
        .unwrap()
        .into::<ControlChange>()
        .unwrap()
        .control
        .epoch;
    agent
        .type_text(&s, epoch, &name.element, "ok", false)
        .await
        .unwrap();
    app.call("revoke_actor", &[("actor", "act_agent1")], None, None)
        .await
        .unwrap();
    assert_eq!(
        code(
            agent
                .type_text(&s, epoch, &name.element, "late", false)
                .await
        ),
        ErrorCode::Unauthenticated
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_connection_never_hands_over_control() {
    let server = Server::start("mock", vec![]);
    let app = &server.a.app;
    let s = new_session(app, ProfileKind::Ephemeral).await;
    let agent = server
        .actor(ActorKind::Agent, "act_agent1", AGENT_SCOPES, None)
        .await;
    let human = server
        .actor(ActorKind::Human, "act_person1", HUMAN_SCOPES, None)
        .await;
    let agent_id = ActorId::parse("act_agent1").unwrap();
    app.assign(&s, &agent_id).await.unwrap();
    let ticket = human.start_stream(&s, 5).await.unwrap();
    let events = human.events(&ticket.events_path).await.unwrap();
    let taken = human
        .request_control(&s, RequestControl::Take { private: true })
        .await
        .unwrap();
    // The person's connection drops.
    drop(events);
    eventually(
        "the session to notice the disconnect",
        Duration::from_secs(20),
        || async {
            app.get_session(&s)
                .await
                .map(|i| i.control.phase == Phase::Disconnected)
                .unwrap_or(false)
        },
    )
    .await;
    let now = app.get_session(&s).await.unwrap().control;
    assert!(now.holder.is_none());
    assert!(now.private, "private mode holds while the person is away");
    assert_eq!(
        code(agent.page_state(&s).await),
        ErrorCode::ObservationRevoked
    );
    assert_eq!(
        code(
            agent
                .navigate(&s, now.epoch, "https://forms.example/form")
                .await
        ),
        ErrorCode::NotController
    );
    assert_eq!(
        code(app.assign(&s, &agent_id).await),
        ErrorCode::ControlConflict
    );
    assert_eq!(code(app.pause(&s).await), ErrorCode::ControlConflict);
    // The person's own input from before the drop is fenced off too.
    assert_eq!(
        code(
            human
                .keyboard(
                    &s,
                    taken.control.epoch,
                    1,
                    vec![KeyEvent::Text { text: "x".into() }]
                )
                .await
        ),
        ErrorCode::StaleEpoch
    );
    let back = human
        .transfer_control(&s, TransferControl::Reconnect)
        .await
        .unwrap();
    assert_eq!(back.control.phase, Phase::HumanControlled);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_runtime_restart_resumes_nothing_and_restore_brings_the_session_back() {
    let mut server = Server::start("mock", vec![]);
    let s = new_session(&server.a.app, ProfileKind::Persistent).await;
    let agent = server
        .actor(ActorKind::Agent, "act_agent1", AGENT_SCOPES, None)
        .await;
    let epoch = server
        .a
        .app
        .assign(&s, &ActorId::parse("act_agent1").unwrap())
        .await
        .unwrap()
        .control
        .epoch;
    agent
        .navigate(&s, epoch, "https://forms.example/form")
        .await
        .unwrap();
    // Kill the runtime without warning, as a crash would.
    server.kill();
    server.start_again();
    let info = server.a.app.get_session(&s).await.unwrap();
    assert_eq!(info.lifecycle, Lifecycle::Closed);
    assert_eq!(info.control.phase, Phase::Paused);
    assert!(info.control.holder.is_none());
    assert!(info.control.epoch > epoch);
    // Actor tokens do not survive a restart; the application mints new ones.
    let old_agent = agent.with_base(&server.base);
    assert_eq!(
        code(old_agent.get_session(&s).await),
        ErrorCode::Unauthenticated
    );
    let agent = server
        .actor(ActorKind::Agent, "act_agent1", AGENT_SCOPES, None)
        .await;
    assert_eq!(
        code(
            agent
                .navigate(&s, epoch, "https://forms.example/form")
                .await
        ),
        ErrorCode::StaleEpoch
    );
    let restored: SessionInfo = server
        .a
        .app
        .call("restore_session", &[("session", s.as_str())], None, None)
        .await
        .unwrap()
        .into()
        .unwrap();
    assert_eq!(restored.lifecycle, Lifecycle::Running);
    assert_eq!(
        restored.control.phase,
        Phase::Paused,
        "restore does not resume"
    );
    let resumed = server
        .a
        .app
        .call("resume_execution", &[("session", s.as_str())], None, None)
        .await
        .unwrap()
        .into::<ControlChange>()
        .unwrap();
    let state = agent.page_state(&s).await.unwrap();
    assert_eq!(state.url.as_deref(), Some("https://forms.example/form"));
    assert_eq!(resumed.control.phase, Phase::AgentControlled);
}

#[tokio::test(flavor = "multi_thread")]
async fn deletion_removes_the_session_and_its_data() {
    let server = Server::start("mock", vec![]);
    let s = new_session(&server.a.app, ProfileKind::Persistent).await;
    let dir = server.state_dir().join("sessions").join(s.as_str());
    assert!(dir.join("profile").exists());
    let report = server.a.app.delete_session(&s).await.unwrap();
    assert!(report.profile_removed && report.downloads_removed && report.media_buffers_dropped);
    assert!(!dir.exists(), "the session's directory is gone");
    assert_eq!(
        code(server.a.app.get_session(&s).await),
        ErrorCode::NotFound
    );
    assert!(
        server.audit_log().contains("delete_session"),
        "the deletion itself is audited"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn unsupported_capabilities_and_versions_are_explicit() {
    let server = Server::start("mock", vec![]);
    let app = &server.a.app;
    let caps = app.capabilities().await.unwrap();
    assert_eq!(caps.engine.name, "mock");
    assert!(caps
        .unsupported_operations
        .contains(&"get_accessibility_tree".to_string()));
    let s = new_session(app, ProfileKind::Ephemeral).await;
    let e = app
        .call(
            "get_accessibility_tree",
            &[("session", s.as_str())],
            None,
            None,
        )
        .await
        .unwrap_err();
    assert_eq!(e.code(), Some(ErrorCode::UnsupportedCapability));
    match app.raw("GET", "/v2/sessions", None, None).await {
        Err(ClientError::Api(e)) => {
            assert_eq!(e.code, ErrorCode::NotFound);
            assert_eq!(e.detail["supported_versions"], json!(["1.0"]));
        }
        other => panic!("{other:?}"),
    }
    // Unknown fields are refused, not ignored: a caller cannot slip in a
    // tenant.
    let bad = json!({"profile": "ephemeral", "tenant": "ten_beta"});
    assert_eq!(
        code(app.call("create_session", &[], Some(bad), None).await),
        ErrorCode::InvalidRequest
    );
    // A destination outside the session's policy is refused before the
    // browser is asked.
    let agent = server
        .actor(ActorKind::Agent, "act_agent1", AGENT_SCOPES, None)
        .await;
    let epoch = app
        .assign(&s, &ActorId::parse("act_agent1").unwrap())
        .await
        .unwrap()
        .control
        .epoch;
    for url in [
        "https://elsewhere.example/",
        "file:///etc/passwd",
        "http://169.254.169.254/latest/meta-data/",
    ] {
        let c = code(agent.navigate(&s, epoch, url).await);
        assert_eq!(c, ErrorCode::DestinationRefused, "{url}");
    }
    // No credential, no answer.
    let anon = Client::with_ca(&server.base, "", &server.ca).unwrap();
    assert_eq!(code(anon.get_session(&s).await), ErrorCode::Unauthenticated);
}

/// Stream tickets: capped per session, each opened once, and a ticket nobody
/// opened never stands in for a live connection.
#[tokio::test(flavor = "multi_thread")]
async fn stream_tickets_are_bounded_and_single_use() {
    let server = Server::start("mock", vec![]);
    let app = &server.a.app;
    let s = new_session(app, ProfileKind::Ephemeral).await;
    let human = server
        .actor(ActorKind::Human, "act_person1", HUMAN_SCOPES, None)
        .await;

    // One ticket, one connection.
    let ticket = human.start_stream(&s, 5).await.unwrap();
    let events = human.events(&ticket.events_path).await.unwrap();
    let again = human.events(&ticket.events_path).await.map(|_| ());
    assert_eq!(code(again), ErrorCode::InvalidRequest);

    // An unopened ticket next to it; then the person takes control and
    // their only open connection drops. The ticket must not keep them
    // "connected".
    let _unopened = human.start_stream(&s, 5).await.unwrap();
    human
        .request_control(&s, RequestControl::Take { private: false })
        .await
        .unwrap();
    drop(events);
    eventually(
        "the disconnect despite an unopened ticket",
        Duration::from_secs(20),
        || async {
            app.get_session(&s)
                .await
                .map(|i| i.control.phase == Phase::Disconnected)
                .unwrap_or(false)
        },
    )
    .await;

    // At most MAX_STREAMS_PER_SESSION (8), open or waiting.
    let mut tickets = 1; // the unopened one above
    while tickets < 8 {
        human.start_stream(&s, 5).await.unwrap();
        tickets += 1;
    }
    assert_eq!(
        code(human.start_stream(&s, 5).await),
        ErrorCode::ResourceExhausted
    );
}

/// Completing the task ends every stream with `ended`: the agent's and the
/// application's as well as the person's. `revoked` is for private mode and
/// permission changes, and completion is neither.
#[tokio::test(flavor = "multi_thread")]
async fn completion_ends_every_stream() {
    let server = Server::start("mock", vec![]);
    let app = &server.a.app;
    let s = new_session(app, ProfileKind::Ephemeral).await;
    let agent = server
        .actor(
            ActorKind::Agent,
            "act_agent1",
            AGENT_SCOPES,
            Some(vec![s.clone()]),
        )
        .await;
    let human = server
        .actor(
            ActorKind::Human,
            "act_person1",
            HUMAN_SCOPES,
            Some(vec![s.clone()]),
        )
        .await;
    app.assign(&s, &ActorId::parse("act_agent1").unwrap())
        .await
        .unwrap();

    let mut streams = Vec::new();
    for (who, c) in [("agent", &agent), ("person", &human), ("application", app)] {
        let ticket = c.start_stream(&s, 10).await.unwrap();
        let mut events = Box::pin(c.events(&ticket.events_path).await.unwrap());
        let first = tokio::time::timeout(Duration::from_secs(10), events.next())
            .await
            .unwrap_or_else(|_| panic!("{who}: no first event"));
        assert!(
            matches!(first, Some(Ok(StreamMessage::Control { .. }))),
            "{who}: {first:?}"
        );
        streams.push((who, events));
    }

    let done = app
        .call("complete_session", &[("session", s.as_str())], None, None)
        .await
        .unwrap();
    assert_eq!(done.status, 200);

    for (who, mut events) in streams {
        let last = loop {
            match tokio::time::timeout(Duration::from_secs(10), events.next()).await {
                Ok(Some(Ok(StreamMessage::Frame { .. } | StreamMessage::Control { .. }))) => {
                    continue
                }
                Ok(other) => break other,
                Err(_) => panic!("{who}: the stream neither ended nor closed within 10 s"),
            }
        };
        assert!(
            matches!(last, Some(Ok(StreamMessage::Ended))),
            "{who}: the stream's last event was {last:?}, not ended"
        );
        assert!(
            matches!(
                tokio::time::timeout(Duration::from_secs(5), events.next()).await,
                Ok(None)
            ),
            "{who}: the stream closes after ended"
        );
    }
}

/// A deletion or a creation cut short by a crash is finished or undone at
/// the next start: a deleted session never comes back with its profile, and
/// a directory no caller was told about does not linger.
#[tokio::test(flavor = "multi_thread")]
async fn interrupted_deletions_and_creations_are_finished_at_start() {
    let mut server = Server::start("mock", vec![]);
    let s = new_session(&server.a.app, ProfileKind::Persistent).await;
    let sessions = server.state_dir().join("sessions");
    let dir = sessions.join(s.as_str());
    server.kill();
    // As if the runtime died after recording the deletion and before the
    // files were gone.
    let state = dir.join("session.json");
    let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&state).unwrap()).unwrap();
    v["lifecycle"] = "deleted".into();
    std::fs::write(&state, serde_json::to_vec(&v).unwrap()).unwrap();
    assert!(dir.join("profile").exists());
    // And as if another died between making its directory and writing it.
    let orphan = sessions.join("ses_0000000000000000000000orphan");
    std::fs::create_dir_all(orphan.join("profile")).unwrap();
    server.start_again();
    assert_eq!(
        code(server.a.app.get_session(&s).await),
        ErrorCode::NotFound
    );
    assert!(!dir.exists(), "the deletion was finished");
    assert!(!orphan.exists(), "the stateless directory was removed");
    // Unreadable state is evidence, not garbage: it stays.
    server.kill();
    let broken = sessions.join("ses_0000000000000000000000broken");
    std::fs::create_dir_all(&broken).unwrap();
    std::fs::write(broken.join("session.json"), b"{not json").unwrap();
    server.start_again();
    assert!(broken.join("session.json").exists());
}

/// A request body over the 16 MiB cap is refused as invalid, without being
/// acted on, and the runtime keeps serving.
#[tokio::test(flavor = "multi_thread")]
async fn an_oversized_request_body_is_refused() {
    let server = Server::start("mock", vec![]);
    let app = &server.a.app;
    let huge = "x".repeat(16 * 1024 * 1024 + 1);
    let r = app
        .call(
            "create_session",
            &[],
            Some(serde_json::json!({ "label": huge })),
            None,
        )
        .await;
    assert_eq!(code(r), ErrorCode::InvalidRequest);
    let listed: serde_json::Value = app
        .call("list_sessions", &[], None, None)
        .await
        .unwrap()
        .body;
    assert_eq!(
        listed["sessions"].as_array().map(Vec::len),
        Some(0),
        "{listed}"
    );
}
