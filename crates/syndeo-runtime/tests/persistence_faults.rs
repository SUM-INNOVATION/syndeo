//! What the runtime does when it cannot record its state.
//!
//! Storage faults are injected at each stage of a durable write (write the
//! temporary file, flush it, rename it, flush the directory) through the
//! `fault-injection` feature, which only test builds have. The mock engine of
//! such a build logs every action it receives, so these tests see exactly what
//! reached the engine. The runtime is a separate process, as in production.
//!
//! The rules:
//! - an action whose admission cannot be recorded is refused before the engine
//!   sees it (`state_not_durable`), and the same request works once storage
//!   is back;
//! - an action whose result cannot be recorded is reported, and remembered,
//!   as of unknown outcome, and never run again;
//! - while a session's state cannot be recorded, nothing that acts is
//!   admitted; control changes that take authority away apply, ones that
//!   grant it are refused;
//! - a session whose creation cannot be recorded never appears;
//! - after a restart, a request whose admission may be on disk answers
//!   `outcome_unknown`, and one whose admission is not runs normally.

mod support;

use serde_json::{json, Value};
use std::path::PathBuf;
use support::*;
use syndeo_runtime_client::{Client, ClientError};
use syndeo_runtime_core::control::Phase;
use syndeo_runtime_core::error::ErrorCode;
use syndeo_runtime_core::ids::{ActorId, SessionId};
use syndeo_runtime_core::model::*;

const STAGES: [&str; 4] = ["write", "flush", "rename", "sync-dir"];

/// The fault file the runtime reads, and the log the mock engine writes.
struct Faults {
    dir: tempfile::TempDir,
}

impl Faults {
    fn new() -> Faults {
        let f = Faults {
            dir: tempfile::tempdir().unwrap(),
        };
        f.clear();
        f
    }

    fn env(&self) -> Vec<(String, String)> {
        vec![
            ("SYNDEO_RUNTIME_FAULTS".into(), self.path("faults")),
            ("SYNDEO_MOCK_ACTION_LOG".into(), self.path("actions.log")),
        ]
    }

    fn path(&self, name: &str) -> String {
        self.dir.path().join(name).display().to_string()
    }

    fn set(&self, line: &str) {
        std::fs::write(self.path("faults"), line).unwrap();
    }

    fn clear(&self) {
        std::fs::write(self.path("faults"), "").unwrap();
    }

    /// What reached the engine since the last `forget_actions`.
    fn actions(&self) -> Vec<String> {
        std::fs::read_to_string(self.path("actions.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn forget_actions(&self) {
        let _ = std::fs::remove_file(self.path("actions.log"));
    }
}

fn code<T: std::fmt::Debug>(r: Result<T, ClientError>) -> ErrorCode {
    match r {
        Err(e) => e.code().unwrap_or_else(|| panic!("not an API error: {e}")),
        Ok(v) => panic!("expected an error, got {v:?}"),
    }
}

fn create_body() -> Value {
    json!(CreateSession {
        profile: ProfileKind::Ephemeral,
        viewport: Viewport::default(),
        network: NetworkPolicy {
            allow_origins: vec!["https://forms.example".into()],
            deny_origins: vec![],
            downloads: false,
        },
        label: Some("persistence faults".into()),
        locale: None,
        idle_timeout_s: None,
        open: true,
    })
}

async fn new_session(app: &Client) -> SessionId {
    app.call("create_session", &[], Some(create_body()), None)
        .await
        .unwrap()
        .into::<SessionInfo>()
        .unwrap()
        .id
}

async fn sessions(app: &Client) -> usize {
    app.call("list_sessions", &[], None, None)
        .await
        .unwrap()
        .body["sessions"]
        .as_array()
        .map(Vec::len)
        .unwrap()
}

async fn status(c: &Client, s: &SessionId) -> SessionStatus {
    c.call("get_session_status", &[("session", s.as_str())], None, None)
        .await
        .unwrap()
        .into::<SessionStatus>()
        .unwrap()
}

fn agent_id() -> ActorId {
    ActorId::parse("act_agent1").unwrap()
}

async fn navigate(
    agent: &Client,
    s: &SessionId,
    epoch: impl serde::Serialize,
    path: &str,
    key: &str,
) -> Result<syndeo_runtime_client::Answer, ClientError> {
    agent
        .call(
            "navigate",
            &[("session", s.as_str())],
            Some(json!({"epoch": epoch, "url": format!("https://forms.example/{path}")})),
            Some(key),
        )
        .await
}

#[tokio::test(flavor = "multi_thread")]
async fn an_admission_that_cannot_be_recorded_never_reaches_the_engine() {
    let faults = Faults::new();
    let server = Server::start_with_env("mock", vec![], faults.env());
    let app = &server.a.app;
    let s = new_session(app).await;
    let agent = server
        .actor(ActorKind::Agent, "act_agent1", AGENT_SCOPES, None)
        .await;
    let epoch = app.assign(&s, &agent_id()).await.unwrap().control.epoch;
    navigate(&agent, &s, epoch, "form", "nav-first-0001")
        .await
        .unwrap();

    for stage in STAGES {
        faults.forget_actions();
        let before = agent.page_state(&s).await.unwrap().revision;
        faults.set(&format!("{stage} session.json"));
        let key = format!("nav-{stage}-0001");

        assert_eq!(
            code(navigate(&agent, &s, epoch, stage, &key).await),
            ErrorCode::StateNotDurable,
            "{stage}"
        );
        assert!(
            faults.actions().is_empty(),
            "{stage}: the engine received {:?}",
            faults.actions()
        );
        assert_eq!(
            agent.page_state(&s).await.unwrap().revision,
            before,
            "{stage}: reads go on, and show no navigation"
        );
        assert!(!status(app, &s).await.state_durable, "{stage}");

        // Anything else that acts is refused the same way while it lasts,
        // with a key or without one.
        assert_eq!(
            code(navigate(&agent, &s, epoch, "other", &format!("nav-{stage}-0002")).await),
            ErrorCode::StateNotDurable,
            "{stage}"
        );
        assert_eq!(
            code(
                agent
                    .call(
                        "scroll",
                        &[("session", s.as_str())],
                        Some(json!({"epoch": epoch, "dy": 100.0})),
                        None
                    )
                    .await
            ),
            ErrorCode::StateNotDurable,
            "{stage}: unkeyed"
        );
        assert!(faults.actions().is_empty(), "{stage}");

        // Storage back: the same request runs, once.
        faults.clear();
        let done = navigate(&agent, &s, epoch, stage, &key).await.unwrap();
        assert_eq!(faults.actions(), ["navigate"], "{stage}");
        assert!(status(app, &s).await.state_durable, "{stage}");
        let again = navigate(&agent, &s, epoch, stage, &key).await.unwrap();
        assert_eq!(again.body, done.body, "{stage}: replayed");
        assert_eq!(faults.actions(), ["navigate"], "{stage}: not run again");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_result_that_cannot_be_recorded_is_unknown_and_never_run_again() {
    let faults = Faults::new();
    let mut server = Server::start_with_env("mock", vec![], faults.env());
    let s = new_session(&server.a.app).await;
    let agent = server
        .actor(ActorKind::Agent, "act_agent1", AGENT_SCOPES, None)
        .await;
    let epoch = server
        .a
        .app
        .assign(&s, &agent_id())
        .await
        .unwrap()
        .control
        .epoch;
    faults.forget_actions();

    // The admission is recorded, the result is not.
    faults.set("rename session.json skip=1");
    let unknown = navigate(&agent, &s, epoch, "form", "nav-unrec-0001").await;
    let err = unknown.as_ref().unwrap_err();
    assert_eq!(err.code(), Some(ErrorCode::OutcomeUnknown), "{err}");
    assert_eq!(faults.actions(), ["navigate"], "it did reach the engine");

    for when in ["at once", "with storage back"] {
        if when == "with storage back" {
            faults.clear();
        }
        assert_eq!(
            code(navigate(&agent, &s, epoch, "form", "nav-unrec-0001").await),
            ErrorCode::OutcomeUnknown,
            "{when}"
        );
        assert_eq!(faults.actions(), ["navigate"], "{when}: never run again");
    }

    // Session-less: a session created whose creation result is not recorded.
    let app = server.a.app.clone();
    let before = sessions(&app).await;
    faults.set("rename idempotency.json skip=1");
    assert_eq!(
        code(
            app.call(
                "create_session",
                &[],
                Some(create_body()),
                Some("create-unrec-0001")
            )
            .await
        ),
        ErrorCode::OutcomeUnknown
    );
    assert_eq!(sessions(&app).await, before + 1, "it was created");
    assert_eq!(
        code(
            app.call(
                "create_session",
                &[],
                Some(create_body()),
                Some("create-unrec-0001")
            )
            .await
        ),
        ErrorCode::OutcomeUnknown
    );
    assert_eq!(sessions(&app).await, before + 1, "and not created twice");

    // After a restart the admission is on disk, the result is not: still
    // unknown, still never run again.
    faults.clear();
    server.kill();
    server.start_again();
    let app = server.a.app.clone();
    let after = sessions(&app).await;
    assert_eq!(
        code(
            app.call(
                "create_session",
                &[],
                Some(create_body()),
                Some("create-unrec-0001")
            )
            .await
        ),
        ErrorCode::OutcomeUnknown
    );
    assert_eq!(
        sessions(&app).await,
        after,
        "not created again after restart"
    );

    // An actor's identical request after a restart: its token is gone, and
    // the one minted anew sends a request at an epoch recovery has passed.
    let agent = server
        .actor(ActorKind::Agent, "act_agent1", AGENT_SCOPES, None)
        .await;
    faults.forget_actions();
    let r = navigate(&agent, &s, epoch, "form", "nav-unrec-0001").await;
    assert!(
        matches!(
            r.as_ref().map_err(|e| e.code()),
            Err(Some(ErrorCode::StaleEpoch | ErrorCode::SessionUnavailable))
        ),
        "{r:?}"
    );
    assert!(faults.actions().is_empty(), "{:?}", faults.actions());
}

#[tokio::test(flavor = "multi_thread")]
async fn after_a_restart_an_admission_that_may_be_on_disk_is_unknown() {
    let faults = Faults::new();
    let mut server = Server::start_with_env("mock", vec![], faults.env());
    for stage in STAGES {
        let app = server.a.app.clone();
        let before = sessions(&app).await;
        let key = format!("create-{stage}-0001");
        faults.set(&format!("{stage} idempotency.json"));
        assert_eq!(
            code(
                app.call("create_session", &[], Some(create_body()), Some(&key))
                    .await
            ),
            ErrorCode::StateNotDurable,
            "{stage}"
        );
        assert_eq!(sessions(&app).await, before, "{stage}: nothing created");

        server.kill();
        faults.clear();
        server.start_again();
        let app = server.a.app.clone();
        let retried = app
            .call("create_session", &[], Some(create_body()), Some(&key))
            .await;
        if stage == "sync-dir" {
            // The rename happened; only its durability is in doubt. The
            // runtime cannot tell, so it never runs it.
            assert_eq!(
                retried.map_err(|e| e.code()).unwrap_err(),
                Some(ErrorCode::OutcomeUnknown),
                "{stage}"
            );
            assert_eq!(sessions(&app).await, before, "{stage}");
        } else {
            // Nothing reached the disk: the request is new, and runs once.
            retried.unwrap_or_else(|e| panic!("{stage}: {e}"));
            assert_eq!(sessions(&app).await, before + 1, "{stage}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn while_state_cannot_be_recorded_control_only_moves_away_from_the_agent() {
    let faults = Faults::new();
    let mut server = Server::start_with_env("mock", vec![], faults.env());
    let app = server.a.app.clone();
    let s = new_session(&app).await;
    let agent = server
        .actor(ActorKind::Agent, "act_agent1", AGENT_SCOPES, None)
        .await;
    let human = server
        .actor(ActorKind::Human, "act_human1", HUMAN_SCOPES, None)
        .await;
    let epoch = app.assign(&s, &agent_id()).await.unwrap().control.epoch;
    faults.forget_actions();
    faults.set("rename session.json");

    // A person takes over: applied, and reported as not recorded.
    let taken = human
        .request_control(&s, RequestControl::Take { private: false })
        .await
        .unwrap();
    assert_eq!(taken.control.phase, Phase::HumanControlled);
    assert!(!taken.durable);
    assert_eq!(
        code(navigate(&agent, &s, epoch, "form", "nav-ctl-0001").await),
        ErrorCode::StateNotDurable
    );

    // A grant is refused, and changes nothing.
    assert_eq!(
        code(
            human
                .transfer_control(&s, TransferControl::Offer { agent: agent_id() })
                .await
        ),
        ErrorCode::StateNotDurable
    );
    assert_eq!(status(&app, &s).await.control.phase, Phase::HumanControlled);

    // Private mode applies; leaving it is a grant, and is refused.
    let private = human.enter_private(&s).await.unwrap();
    assert!(private.control.private);
    assert!(!private.durable);
    assert_eq!(
        code(human.exit_private(&s).await),
        ErrorCode::StateNotDurable
    );
    let st = status(&app, &s).await;
    assert_eq!(st.control.phase, Phase::HumanControlled);
    assert!(st.control.private);
    assert!(!st.state_durable);
    assert!(faults.actions().is_empty(), "{:?}", faults.actions());

    // The runtime stops before any of it is recorded: the session comes back
    // from its last recorded state, paused with nobody holding control.
    server.kill();
    server.start_again();
    let app = server.a.app.clone();
    let st = status(&app, &s).await;
    assert_eq!(st.control.phase, Phase::Paused);
    assert_eq!(st.control.holder, None);
    assert!(!st.state_durable, "the fault is still there");
    assert_eq!(
        code(app.assign(&s, &agent_id()).await),
        ErrorCode::StateNotDurable,
        "no grant while nothing can be recorded"
    );

    // Storage back: grants work, and are recorded.
    faults.clear();
    let assigned = app.assign(&s, &agent_id()).await.unwrap();
    assert!(assigned.durable);
    assert!(status(&app, &s).await.state_durable);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_whose_creation_cannot_be_recorded_never_appears() {
    let faults = Faults::new();
    let server = Server::start_with_env("mock", vec![], faults.env());
    let app = &server.a.app;
    for stage in STAGES {
        faults.set(&format!("{stage} session.json"));
        assert_eq!(
            code(
                app.call("create_session", &[], Some(create_body()), None)
                    .await
            ),
            ErrorCode::StateNotDurable,
            "{stage}"
        );
        assert_eq!(sessions(app).await, 0, "{stage}");
        let dirs: Vec<PathBuf> = std::fs::read_dir(server.state_dir().join("sessions"))
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .collect();
        assert!(dirs.is_empty(), "{stage}: {dirs:?}");
    }
    faults.clear();
    new_session(app).await;
    assert_eq!(sessions(app).await, 1);
}
