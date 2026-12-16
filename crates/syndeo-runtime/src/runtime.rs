//! Sessions, and the execution of every operation under its rules.
//!
//! The order of checks for each request is fixed: caller kind and scope;
//! capability; session ownership (another tenant's session is `not_found`);
//! idempotency; control authority (observe, input, or a transition); then the
//! engine, with the fence re-checked immediately before every dispatch.

use crate::audit::{Audit, Entry, Target};
use crate::auth::{Auth, Principal};
use crate::egress::{Egress, EgressPolicy, OriginPattern};
use crate::engine::{Engine, Frame, Page, StartSpec};
use crate::netns::SessionNet;
use crate::util;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use syndeo_runtime_core::control::{Caller, Command, Control, ControlView, Phase};
use syndeo_runtime_core::error::{ApiError, ErrorCode, Retry};
use syndeo_runtime_core::idempotency::{request_digest, Admit, Binding, IdempotencyKey, Store};
use syndeo_runtime_core::ids::{ActorId, ApplicationId, Epoch, SessionId, StreamId, TenantId};
use syndeo_runtime_core::model::*;
use syndeo_runtime_core::ops::{
    Authority, CallerKind, Capability, Keyed, OperationSpec, OPERATIONS,
};
use syndeo_runtime_core::API_VERSION;
use tokio::sync::{broadcast, mpsc, watch};

pub struct Config {
    pub state_dir: PathBuf,
    pub max_sessions: usize,
    /// Non-public addresses sessions may reach (operator decision).
    pub private_exceptions: Vec<SocketAddr>,
    pub audit_retained_days: u32,
    /// More than this many browser restarts within `restart_window` and the
    /// session fails instead of restarting again.
    pub restart_limit: u32,
    pub restart_window: Duration,
    pub max_upload_bytes: usize,
    /// Sessions one tenant may hold at once, for tenants the operator gave
    /// a quota of their own (`tenants` in the applications file).
    pub tenant_sessions: HashMap<TenantId, usize>,
    /// Sessions any other tenant may hold at once.
    pub default_tenant_sessions: usize,
    /// Connections one session's egress proxy holds open at once.
    pub egress_connections: usize,
    /// Set: each session's browser gets its own network namespace, made by
    /// this program run as `session-net` (`netns.rs`). Unset: the proxy
    /// listens on the host's loopback.
    pub network_helper: Option<PathBuf>,
}

impl Config {
    pub fn new(state_dir: PathBuf) -> Config {
        Config {
            state_dir,
            max_sessions: 16,
            private_exceptions: Vec::new(),
            audit_retained_days: 30,
            restart_limit: 3,
            restart_window: Duration::from_secs(300),
            max_upload_bytes: 10 * 1024 * 1024,
            tenant_sessions: HashMap::new(),
            default_tenant_sessions: 16,
            egress_connections: 64,
            network_helper: None,
        }
    }

    /// The most sessions `tenant` may hold at once.
    pub fn tenant_quota(&self, tenant: &TenantId) -> usize {
        self.tenant_sessions
            .get(tenant)
            .copied()
            .unwrap_or(self.default_tenant_sessions)
    }
}

/// What is written to `session.json`.
#[derive(Serialize, Deserialize)]
struct Persisted {
    id: SessionId,
    tenant: TenantId,
    application: ApplicationId,
    created_at: String,
    profile: ProfileKind,
    viewport: Viewport,
    network: NetworkPolicy,
    label: Option<String>,
    locale: Option<String>,
    control: Control,
    lifecycle: Lifecycle,
    idempotency: Store,
    restarts: u32,
    last_agent: Option<ActorId>,
    last_url: Option<String>,
}

struct Inner {
    control: Control,
    lifecycle: Lifecycle,
    idempotency: Store,
    restarts: u32,
    restart_times: Vec<u64>,
    last_agent: Option<ActorId>,
    last_url: Option<String>,
    /// Highest input sequence number seen per credential.
    input_seq: HashMap<String, u64>,
}

/// How long a finished idempotent request's result is kept for replay.
pub const IDEMPOTENCY_TTL: Duration = Duration::from_secs(24 * 3600);

/// Streams one session may have at once, open or waiting to be opened.
pub const MAX_STREAMS_PER_SESSION: usize = 8;

/// A stream ticket nobody opens within this long is dropped.
pub const STREAM_TICKET_TTL: Duration = Duration::from_secs(30);

struct StreamSub {
    caller: Caller,
    credential: String,
    revoke: watch::Sender<Option<String>>,
    issued: Instant,
    /// A ticket opens one connection, once.
    opened: bool,
}

pub struct Session {
    pub id: SessionId,
    pub tenant: TenantId,
    pub application: ApplicationId,
    created_at: String,
    profile: ProfileKind,
    viewport: Viewport,
    network: NetworkPolicy,
    policy: EgressPolicy,
    label: Option<String>,
    locale: Option<String>,
    dir: PathBuf,
    inner: Mutex<Inner>,
    page: RwLock<Option<Arc<dyn Page>>>,
    egress: Mutex<Option<Arc<Egress>>>,
    /// One input operation at a time per session.
    input: tokio::sync::Mutex<()>,
    /// Lifecycle changes (open, close, restart) one at a time.
    lifecycle_lock: tokio::sync::Mutex<()>,
    /// Held for writing across a control transition and its revocations; held
    /// for reading by each stream while it decides whether to send a frame.
    gate: tokio::sync::RwLock<()>,
    frames: watch::Sender<Option<Frame>>,
    _frames_keepalive: watch::Receiver<Option<Frame>>,
    control_events: broadcast::Sender<ControlView>,
    streams: Mutex<HashMap<StreamId, StreamSub>>,
    /// Starting and stopping the screencast, one at a time, so a stream that
    /// starts just as the last one ends does not lose its frames.
    cast: tokio::sync::Mutex<()>,
    generation: AtomicU64,
    closing: AtomicBool,
    /// Set when the session's state could not be written, cleared when a
    /// write succeeds. While set, nothing that acts is admitted.
    unsaved: AtomicBool,
}

impl Session {
    fn page(&self) -> Result<Arc<dyn Page>, ApiError> {
        let lifecycle = self.inner.lock().unwrap().lifecycle;
        if lifecycle != Lifecycle::Running {
            return Err(ApiError::new(
                ErrorCode::SessionUnavailable,
                format!("the session's browser is not running ({lifecycle:?})"),
            )
            .with_detail(json!({ "lifecycle": lifecycle })));
        }
        self.page.read().unwrap().clone().ok_or_else(|| {
            ApiError::new(
                ErrorCode::SessionUnavailable,
                "the session's browser is not running",
            )
        })
    }

    fn profile_dir(&self) -> PathBuf {
        self.dir.join("profile")
    }

    /// The session's state as it is written to disk.
    fn snapshot(&self, inner: &Inner) -> Persisted {
        Persisted {
            id: self.id.clone(),
            tenant: self.tenant.clone(),
            application: self.application.clone(),
            created_at: self.created_at.clone(),
            profile: self.profile,
            viewport: self.viewport,
            network: self.network.clone(),
            label: self.label.clone(),
            locale: self.locale.clone(),
            control: inner.control.clone(),
            lifecycle: inner.lifecycle,
            idempotency: inner.idempotency.clone(),
            restarts: inner.restarts,
            last_agent: inner.last_agent.clone(),
            last_url: inner.last_url.clone(),
        }
    }

    /// Write `state` as the session's state. A failure marks the session as
    /// not durable until a later write succeeds.
    fn write_state(&self, state: &Persisted) -> std::io::Result<()> {
        let bytes = serde_json::to_vec_pretty(state).expect("session state serializes");
        let r = crate::util::write_atomic(&self.dir.join("session.json"), &bytes);
        match &r {
            Ok(()) => {
                if self.unsaved.swap(false, Ordering::SeqCst) {
                    tracing::info!(session = %self.id, "session state is recorded again");
                }
            }
            Err(e) => {
                self.unsaved.store(true, Ordering::SeqCst);
                tracing::error!(session = %self.id, error = %e, "could not record session state");
            }
        }
        r
    }

    /// Record the session's current state.
    fn persist(&self, inner: &Inner) -> std::io::Result<()> {
        self.write_state(&self.snapshot(inner))
    }

    /// Whether the session's state on disk is its current state.
    fn durable(&self) -> bool {
        !self.unsaved.load(Ordering::SeqCst)
    }

    /// Before admitting anything that acts: if an earlier write failed, try
    /// again, and refuse if it fails again.
    fn ensure_durable(&self, inner: &Inner) -> Result<(), ApiError> {
        if self.durable() {
            return Ok(());
        }
        self.persist(inner).map_err(|_| not_durable())
    }

    fn info(&self, engine: &EngineInfo) -> SessionInfo {
        let inner = self.inner.lock().unwrap();
        let sandboxed = self
            .page
            .read()
            .unwrap()
            .as_ref()
            .map(|p| p.sandboxed())
            .unwrap_or(false);
        SessionInfo {
            id: self.id.clone(),
            profile: self.profile,
            lifecycle: inner.lifecycle,
            control: inner.control.view(),
            viewport: self.viewport,
            network: self.network.clone(),
            label: self.label.clone(),
            created_at: self.created_at.clone(),
            engine: EngineInfo {
                sandboxed,
                ..engine.clone()
            },
            restarts: inner.restarts,
        }
    }

    /// Close every stream whose caller `which` selects, and tell it why.
    fn revoke_streams(&self, which: impl Fn(&Caller) -> bool, reason: &str) -> usize {
        let mut streams = self.streams.lock().unwrap();
        let ids: Vec<StreamId> = streams
            .iter()
            .filter(|(_, s)| which(&s.caller))
            .map(|(id, _)| id.clone())
            .collect();
        for id in &ids {
            if let Some(sub) = streams.remove(id) {
                sub.revoke.send_replace(Some(reason.to_owned()));
            }
        }
        ids.len()
    }

    /// Stop the screencast when no stream is open or waiting to be opened.
    async fn stop_cast_if_unwatched(&self) {
        let _cast = self.cast.lock().await;
        let unwatched = {
            let mut streams = self.streams.lock().unwrap();
            streams.retain(|_, x| x.opened || x.issued.elapsed() < STREAM_TICKET_TTL);
            streams.is_empty()
        };
        if unwatched {
            if let Ok(page) = self.page() {
                let _ = page.stop_screencast().await;
            }
        }
    }

    /// Whether the session is in a terminal phase.
    fn has_ended(&self) -> bool {
        self.inner.lock().unwrap().control.phase().is_terminal()
    }

    fn observation_allowed(&self, caller: &Caller) -> bool {
        self.inner
            .lock()
            .unwrap()
            .control
            .check_observe(caller)
            .is_ok()
    }
}

fn create_private_dir(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
}

fn dir_size(path: &Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![path.to_path_buf()];
    while let Some(p) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&p) else {
            continue;
        };
        for e in rd.flatten() {
            match e.metadata() {
                Ok(m) if m.is_dir() => stack.push(e.path()),
                Ok(m) => total += m.len(),
                Err(_) => {}
            }
        }
    }
    total
}

pub struct Runtime {
    pub cfg: Config,
    pub engine: Arc<dyn Engine>,
    pub auth: Arc<Auth>,
    pub audit: Audit,
    sessions: RwLock<HashMap<SessionId, Arc<Session>>>,
    /// Sessions being created and not yet in `sessions`, by tenant, counted
    /// against the session limit and the tenant's quota. Always locked
    /// before `sessions`, never after.
    creating: Mutex<HashMap<TenantId, usize>>,
    /// Keys for operations without a session (create_session).
    idempotency: Mutex<Store>,
}

/// A place under the session limit and the tenant's quota, held while a
/// session is created. It is given back when the session is inserted, or
/// when the creation fails.
struct Reservation<'a> {
    rt: &'a Runtime,
    tenant: TenantId,
    held: bool,
}

fn release(creating: &mut HashMap<TenantId, usize>, tenant: &TenantId) {
    if let Some(n) = creating.get_mut(tenant) {
        *n -= 1;
        if *n == 0 {
            creating.remove(tenant);
        }
    }
}

impl Reservation<'_> {
    /// Insert the session and give the place back while holding the count,
    /// so no check sees the session counted twice or not at all.
    fn insert(mut self, id: SessionId, session: Arc<Session>) {
        let mut creating = self.rt.creating.lock().unwrap();
        self.rt.sessions.write().unwrap().insert(id, session);
        release(&mut creating, &self.tenant);
        self.held = false;
    }
}

impl Drop for Reservation<'_> {
    fn drop(&mut self) {
        if self.held {
            release(&mut self.rt.creating.lock().unwrap(), &self.tenant);
        }
    }
}

/// The result of one operation: HTTP status and JSON body, plus the session's
/// control epoch to report in a header.
pub struct Outcome {
    pub status: u16,
    pub body: Value,
    pub epoch: Option<Epoch>,
}

fn ok(body: impl Serialize) -> Result<Value, ApiError> {
    serde_json::to_value(body).map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))
}

fn parse<T: serde::de::DeserializeOwned>(body: &Value) -> Result<T, ApiError> {
    let body = if body.is_null() {
        json!({})
    } else {
        body.clone()
    };
    serde_json::from_value(body)
        .map_err(|e| ApiError::new(ErrorCode::InvalidRequest, format!("bad request body: {e}")))
}

fn epoch_of(body: &Value) -> Result<Epoch, ApiError> {
    body.get("epoch")
        .and_then(Value::as_u64)
        .map(Epoch)
        .ok_or_else(|| {
            ApiError::new(
                ErrorCode::InvalidRequest,
                "input requests carry the control epoch they were decided at",
            )
        })
}

fn caller_kind(c: &Caller) -> CallerKind {
    match c {
        Caller::Application | Caller::System => CallerKind::Application,
        Caller::Agent(_) => CallerKind::Agent,
        Caller::Human(_) => CallerKind::Human,
    }
}

/// Errors that prove nothing reached the page: the key may be used again.
/// Refused before acting, because the state that admitting the request
/// would change could not be recorded. Nothing reached the browser.
fn not_durable() -> ApiError {
    ApiError::new(
        ErrorCode::StateNotDurable,
        "the runtime could not record the session's state, so it did nothing; retry after a backoff",
    )
}

/// After acting: the browser may have acted, but the result could not be
/// recorded, so it is reported, and remembered, as of unknown outcome.
fn unrecorded() -> ApiError {
    ApiError::new(
        ErrorCode::OutcomeUnknown,
        "the action may have taken effect, but the runtime could not record it; observe the session before deciding what to do",
    )
    .with_detail(json!({ "cause": "state_not_durable" }))
}

/// Operations refused while a session's state cannot be recorded: anything
/// that acts on the page, and lifecycle changes that start a browser. Reads,
/// and changes that only stop things (close, suspend, delete, complete), go
/// ahead; control changes decide for themselves (`grants_authority`).
fn needs_durable_state(spec: &OperationSpec) -> bool {
    spec.authority == Authority::Input
        || matches!(
            spec.name,
            "open_session" | "resume_session" | "restore_session"
        )
}

/// Control changes that give an agent authority or observation it did not
/// have. They are recorded before they take effect, and refused when they
/// cannot be. Every other change takes authority away, and applies at once
/// whether or not it can be recorded.
fn grants_authority(command: &Command) -> bool {
    matches!(
        command,
        Command::AssignAgent { .. }
            | Command::OfferToAgent { .. }
            | Command::AcceptOffer
            | Command::ExitPrivate
            | Command::AllowAgentObservation
            | Command::Reconnect
    )
}

fn refused_before_effect(code: ErrorCode) -> bool {
    use ErrorCode::*;
    matches!(
        code,
        StateNotDurable
            | RequestTimeout
            | InvalidRequest
            | Unauthenticated
            | Forbidden
            | NotFound
            | ControlConflict
            | StaleEpoch
            | NotController
            | ObservationRevoked
            | StaleElementReference
            | StaleViewport
            | ElementNotFound
            | UnsupportedCapability
            | SessionUnavailable
            | DestinationRefused
            | RateLimited
            | ResourceExhausted
    )
}

impl Runtime {
    pub fn new(
        cfg: Config,
        engine: Arc<dyn Engine>,
        auth: Arc<Auth>,
    ) -> anyhow::Result<Arc<Runtime>> {
        create_private_dir(&cfg.state_dir.join("sessions"))?;
        let audit = Audit::open(Some(cfg.state_dir.join("audit.jsonl")))?;
        let rt = Arc::new(Runtime {
            cfg,
            engine,
            auth,
            audit,
            sessions: RwLock::new(HashMap::new()),
            creating: Mutex::new(HashMap::new()),
            idempotency: Mutex::new(Store::new(10_000)),
        });
        rt.load_keys()?;
        rt.load()?;
        rt.prune_audit();
        Ok(rt)
    }

    /// Apply the audit retention period now. The server calls this at
    /// startup and hourly.
    pub fn prune_audit(&self) {
        match self.audit.prune(self.cfg.audit_retained_days) {
            Ok(0) => {}
            Ok(n) => tracing::info!(
                dropped = n,
                days = self.cfg.audit_retained_days,
                "audit retention applied"
            ),
            Err(e) => tracing::error!(error = %e, "audit retention failed"),
        }
    }

    /// Read sessions back after a restart. Nothing resumes on its own: every
    /// session comes back closed, with control paused and no holder, and every
    /// request that was running is recorded as of unknown outcome.
    fn load(&self) -> anyhow::Result<()> {
        let dir = self.cfg.state_dir.join("sessions");
        for entry in std::fs::read_dir(&dir)?.flatten() {
            let path = entry.path().join("session.json");
            let bytes = match std::fs::read(&path) {
                Ok(b) => b,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound && entry.path().is_dir() => {
                    // Created, but stopped before its first state was
                    // written, so no caller was ever told of it.
                    tracing::warn!(path = %entry.path().display(), "removing a session directory without state");
                    let _ = std::fs::remove_dir_all(entry.path());
                    let _ = util::sync_dir(&entry.path());
                    continue;
                }
                Err(e) => {
                    tracing::error!(path = %path.display(), error = %e, "unreadable session state; left in place");
                    continue;
                }
            };
            let p: Persisted = match serde_json::from_slice(&bytes) {
                Ok(p) => p,
                Err(e) => {
                    tracing::error!(path = %path.display(), error = %e, "unreadable session state; left in place");
                    continue;
                }
            };
            let mut idempotency = p.idempotency;
            idempotency.recover(util::unix_ms());
            let lifecycle = match p.lifecycle {
                Lifecycle::Deleted => {
                    // Deleted, but stopped before the files were gone:
                    // finish the deletion rather than bring it back.
                    let _ = std::fs::remove_dir_all(entry.path());
                    let _ = util::sync_dir(&entry.path());
                    continue;
                }
                Lifecycle::Failed => Lifecycle::Failed,
                Lifecycle::Created => Lifecycle::Created,
                _ => Lifecycle::Closed,
            };
            let session = self.make_session(
                p.id,
                p.tenant,
                p.application,
                p.created_at,
                p.profile,
                p.viewport,
                p.network,
                p.label,
                p.locale,
                entry.path(),
                Inner {
                    control: p.control.recover(),
                    lifecycle,
                    idempotency,
                    restarts: p.restarts,
                    restart_times: Vec::new(),
                    last_agent: p.last_agent,
                    last_url: p.last_url,
                    input_seq: HashMap::new(),
                },
            )?;
            if session.profile == ProfileKind::Ephemeral {
                let _ = std::fs::remove_dir_all(session.profile_dir());
            }
            // A failure marks the session; whatever acts on it first records
            // its state again, or is refused.
            let _ = session.persist(&session.inner.lock().unwrap());
            self.sessions
                .write()
                .unwrap()
                .insert(session.id.clone(), session);
        }
        Ok(())
    }

    fn keys_path(&self) -> PathBuf {
        self.cfg.state_dir.join("idempotency.json")
    }

    /// Read back the keys of operations without a session (create_session).
    /// Anything that was running becomes of unknown outcome. Unreadable
    /// records stop the start: forgetting them could create a session twice.
    fn load_keys(&self) -> anyhow::Result<()> {
        let mut store = match std::fs::read(self.keys_path()) {
            Ok(bytes) => serde_json::from_slice::<Store>(&bytes).map_err(|e| {
                anyhow::anyhow!(
                    "{}: unreadable idempotency records: {e}",
                    self.keys_path().display()
                )
            })?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Store::new(10_000),
            Err(e) => return Err(e.into()),
        };
        store.recover(util::unix_ms());
        *self.idempotency.lock().unwrap() = store;
        Ok(())
    }

    fn write_keys(&self, store: &Store) -> std::io::Result<()> {
        let bytes = serde_json::to_vec(store).expect("idempotency records serialize");
        let r = util::write_atomic(&self.keys_path(), &bytes);
        if let Err(e) = &r {
            tracing::error!(error = %e, "could not record idempotency records");
        }
        r
    }

    #[allow(clippy::too_many_arguments)]
    fn make_session(
        &self,
        id: SessionId,
        tenant: TenantId,
        application: ApplicationId,
        created_at: String,
        profile: ProfileKind,
        viewport: Viewport,
        network: NetworkPolicy,
        label: Option<String>,
        locale: Option<String>,
        dir: PathBuf,
        inner: Inner,
    ) -> Result<Arc<Session>, ApiError> {
        let parse_all = |v: &[String]| -> Result<Vec<OriginPattern>, ApiError> {
            v.iter()
                .map(|o| {
                    OriginPattern::parse(o).map_err(|e| ApiError::new(ErrorCode::InvalidRequest, e))
                })
                .collect()
        };
        let policy = EgressPolicy {
            allow: parse_all(&network.allow_origins)?,
            deny: parse_all(&network.deny_origins)?,
            private_exceptions: self.cfg.private_exceptions.clone(),
        };
        let (frames, frames_rx) = watch::channel(None);
        Ok(Arc::new(Session {
            id,
            tenant,
            application,
            created_at,
            profile,
            viewport,
            network,
            policy,
            label,
            locale,
            dir,
            inner: Mutex::new(inner),
            page: RwLock::new(None),
            egress: Mutex::new(None),
            input: tokio::sync::Mutex::new(()),
            lifecycle_lock: tokio::sync::Mutex::new(()),
            gate: tokio::sync::RwLock::new(()),
            frames,
            _frames_keepalive: frames_rx,
            control_events: broadcast::channel(64).0,
            streams: Mutex::new(HashMap::new()),
            cast: tokio::sync::Mutex::new(()),
            generation: AtomicU64::new(0),
            closing: AtomicBool::new(false),
            unsaved: AtomicBool::new(false),
        }))
    }

    fn session(&self, p: &Principal, id: &str) -> Result<Arc<Session>, ApiError> {
        let not_found = || ApiError::new(ErrorCode::NotFound, "no such session");
        let id = SessionId::parse(id).map_err(|_| not_found())?;
        let s = self
            .sessions
            .read()
            .unwrap()
            .get(&id)
            .cloned()
            .ok_or_else(not_found)?;
        // Another tenant's session, or one outside the token's restriction,
        // is indistinguishable from one that does not exist.
        if s.tenant != p.tenant || !p.may_use(&s.id) {
            return Err(not_found());
        }
        Ok(s)
    }

    fn audit(
        &self,
        p: &Principal,
        session: Option<&SessionId>,
        op: &str,
        outcome: &str,
        epoch: Option<Epoch>,
        target: Target,
    ) {
        self.audit.record(Entry {
            tenant: &p.tenant,
            application: &p.application,
            caller: &p.caller,
            session,
            operation: op,
            outcome,
            epoch,
            target,
        });
    }

    pub fn capabilities(&self) -> Capabilities {
        let caps = self.engine.capabilities();
        Capabilities {
            api_versions: vec![API_VERSION],
            runtime_version: env!("CARGO_PKG_VERSION").into(),
            engine: self.engine.info(),
            unsupported_operations: OPERATIONS
                .iter()
                .filter(|o| o.capability.is_some_and(|c| !caps.contains(&c)))
                .map(|o| o.name.to_owned())
                .collect(),
            capabilities: caps,
        }
    }

    /// Execute one operation.
    pub async fn execute(
        self: &Arc<Self>,
        p: &Principal,
        spec: &'static OperationSpec,
        ids: &[(&'static str, String)],
        body: Value,
        key: Option<&str>,
        timeout: Option<Duration>,
    ) -> Result<Outcome, ApiError> {
        if !spec.callers.contains(&caller_kind(&p.caller)) {
            return Err(ApiError::new(
                ErrorCode::Forbidden,
                format!("{} is not for this kind of caller", spec.name),
            ));
        }
        if !p.has_scope(spec.scope) {
            return Err(ApiError::new(
                ErrorCode::Forbidden,
                format!("the credential lacks the {} scope", spec.scope),
            ));
        }
        if let Some(cap) = spec.capability {
            if !self.engine.capabilities().contains(&cap) {
                return Err(ApiError::unsupported(cap.as_str()));
            }
        }
        let key = key.map(IdempotencyKey::parse).transpose()?;
        if spec.keyed == Keyed::Required && key.is_none() {
            return Err(ApiError::new(
                ErrorCode::IdempotencyKeyRequired,
                format!("{} needs an Idempotency-Key", spec.name),
            ));
        }
        let id_of = |name: &str| ids.iter().find(|(n, _)| *n == name).map(|(_, v)| v.clone());
        let session = match id_of("session") {
            Some(id) => Some(self.session(p, &id)?),
            None => None,
        };

        // Idempotency: decide before doing anything. A key already seen is
        // answered from its record (replayed, unknown, in progress, reused)
        // whatever the state of storage; only a request about to run needs
        // its admission on disk.
        let binding = match (&key, spec.keyed) {
            (Some(k), Keyed::Optional | Keyed::Required) => Some(Binding {
                principal: p.credential.clone(),
                session: session.as_ref().map(|s| s.id.clone()),
                key: k.clone(),
            }),
            _ => None,
        };
        if let Some(b) = &binding {
            let digest = request_digest(spec.name, &json!({ "ids": ids, "body": body }));
            // Admission is decided on a copy of the records, the copy is
            // written, and only then adopted. The browser is never asked to
            // act on a request whose admission is not on disk, and a crash
            // from then on is remembered as an unknown outcome, never
            // forgotten and run again.
            let admitted = match &session {
                Some(s) => {
                    let mut inner = s.inner.lock().unwrap();
                    let now = util::unix_ms();
                    inner
                        .idempotency
                        .expire(now, IDEMPOTENCY_TTL.as_millis() as u64);
                    let mut store = inner.idempotency.clone();
                    let r = store.admit(b.clone(), &digest, now)?;
                    if r == Admit::Execute {
                        let mut state = s.snapshot(&inner);
                        state.idempotency = store.clone();
                        s.write_state(&state).map_err(|_| not_durable())?;
                    }
                    inner.idempotency = store;
                    r
                }
                None => {
                    let mut store = self.idempotency.lock().unwrap();
                    let now = util::unix_ms();
                    store.expire(now, IDEMPOTENCY_TTL.as_millis() as u64);
                    let mut next = store.clone();
                    let r = next.admit(b.clone(), &digest, now)?;
                    if r == Admit::Execute {
                        self.write_keys(&next).map_err(|_| not_durable())?;
                    }
                    *store = next;
                    r
                }
            };
            if let Admit::Replay { status, response } = admitted {
                return Ok(Outcome {
                    status,
                    body: response,
                    epoch: session
                        .as_ref()
                        .map(|s| s.inner.lock().unwrap().control.epoch()),
                });
            }
        }

        // Without a key there is no admission record to write, so nothing that
        // acts is admitted unless the session's state is on disk. (With a key,
        // writing the admission recorded the whole state.)
        if binding.is_none() {
            if let Some(s) = &session {
                if needs_durable_state(spec) {
                    s.ensure_durable(&s.inner.lock().unwrap())?;
                }
            }
        }

        let limit = Duration::from_millis(spec.max_timeout_ms as u64);
        let deadline = timeout
            .unwrap_or(Duration::from_millis(spec.timeout_ms as u64))
            .min(limit);
        let run = self.dispatch(p, spec, session.clone(), id_of, &body, deadline);
        let mut result = match tokio::time::timeout(deadline, run).await {
            Ok(r) => r,
            Err(_) => Err(ApiError::new(
                ErrorCode::Timeout,
                format!("{} did not finish in time", spec.name),
            )),
        };

        if let Some(b) = &binding {
            let now = util::unix_ms();
            let finish = |store: &mut Store| match &result {
                Ok((status, v)) => store.finish(b, *status, v.clone(), now),
                Err(e)
                    if e.code.retry() == Retry::Reconcile
                        || e.detail.get("steps_done").is_some() =>
                {
                    store.mark_unknown(b, now)
                }
                Err(e) if refused_before_effect(e.code) => store.abandon(b),
                Err(e) => store.finish(
                    b,
                    e.code.http_status(),
                    serde_json::to_value(e).unwrap_or_default(),
                    now,
                ),
            };
            // Whether the browser may have acted on it.
            let acted = !matches!(&result, Err(e) if refused_before_effect(e.code));
            let recorded = match &session {
                Some(s) => {
                    let mut inner = s.inner.lock().unwrap();
                    finish(&mut inner.idempotency);
                    let r = s.persist(&inner);
                    if r.is_err() && acted {
                        inner.idempotency.mark_unknown(b, now);
                    }
                    r
                }
                None => {
                    let mut store = self.idempotency.lock().unwrap();
                    finish(&mut store);
                    let r = self.write_keys(&store);
                    if r.is_err() && acted {
                        store.mark_unknown(b, now);
                    }
                    r
                }
            };
            // A result the disk does not hold is never reported as known, and
            // never replayed: the same key now answers `outcome_unknown`. (A
            // refusal did nothing, so it stands.)
            if recorded.is_err() && acted {
                result = Err(unrecorded());
            }
        }

        let epoch = session
            .as_ref()
            .map(|s| s.inner.lock().unwrap().control.epoch());
        if !matches!(
            spec.audit,
            syndeo_runtime_core::ops::Audit::None | syndeo_runtime_core::ops::Audit::Transition
        ) {
            let outcome = match &result {
                Ok(_) => "ok",
                Err(e) => e.code.as_str(),
            };
            self.audit(
                p,
                session.as_ref().map(|s| &s.id),
                spec.name,
                outcome,
                epoch,
                redacted_target(spec.name, &body),
            );
        }
        result.map(|(status, body)| Outcome {
            status,
            body,
            epoch,
        })
    }

    async fn dispatch(
        self: &Arc<Self>,
        p: &Principal,
        spec: &'static OperationSpec,
        session: Option<Arc<Session>>,
        id_of: impl Fn(&str) -> Option<String>,
        body: &Value,
        deadline: Duration,
    ) -> Result<(u16, Value), ApiError> {
        let need = || {
            session
                .clone()
                .ok_or_else(|| ApiError::new(ErrorCode::InvalidRequest, "no session in the path"))
        };
        let engine = self.engine.info();
        let r = |v: Result<Value, ApiError>| v.map(|v| (200u16, v));
        match spec.name {
            "capabilities" | "get_supported_capabilities" => r(ok(self.capabilities())),
            "get_runtime_version" => r(ok(RuntimeVersion {
                runtime: env!("CARGO_PKG_VERSION").into(),
                api: API_VERSION,
                engine,
            })),
            "get_health" => r(ok(Health {
                live: true,
                ready: true,
            })),
            "issue_actor_token" => {
                let req: IssueActorToken = parse(body)?;
                if let Some(ids) = &req.sessions {
                    for id in ids {
                        self.session(p, id.as_str())?;
                    }
                }
                let t = self.auth.issue(p, req)?;
                Ok((201, ok(t)?))
            }
            "revoke_actor" => {
                let actor = ActorId::parse(&id_of("actor").unwrap_or_default())
                    .map_err(|_| ApiError::new(ErrorCode::NotFound, "no such actor"))?;
                let n = self.auth.revoke(p, &actor);
                r(ok(Revoked {
                    actor,
                    tokens_revoked: n,
                }))
            }
            "create_session" => {
                let req: CreateSession = parse(body)?;
                Ok((201, ok(self.create_session(p, req).await?)?))
            }
            "list_sessions" => {
                let sessions = self
                    .sessions
                    .read()
                    .unwrap()
                    .values()
                    .filter(|s| s.tenant == p.tenant)
                    .cloned()
                    .collect::<Vec<_>>();
                r(ok(SessionList {
                    sessions: sessions.iter().map(|s| s.info(&engine)).collect(),
                }))
            }
            "get_resource_usage" => r(ok(self.resource_usage(p))),
            _ => {
                let s = need()?;
                self.session_op(p, spec, &s, id_of, body, deadline).await
            }
        }
    }

    async fn create_session(
        self: &Arc<Self>,
        p: &Principal,
        req: CreateSession,
    ) -> Result<SessionInfo, ApiError> {
        req.viewport
            .validate()
            .map_err(|e| ApiError::new(ErrorCode::InvalidRequest, e))?;
        if let Some(l) = &req.label {
            if l.len() > 200 {
                return Err(ApiError::new(
                    ErrorCode::InvalidRequest,
                    "label is at most 200 bytes",
                ));
            }
        }
        if let Some(l) = &req.locale {
            if l.len() > 35 || !l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                return Err(ApiError::new(
                    ErrorCode::InvalidRequest,
                    "locale must be a BCP 47 tag",
                ));
            }
        }
        if req.profile == ProfileKind::Persistent
            && !self
                .engine
                .capabilities()
                .contains(&Capability::PersistentProfiles)
        {
            return Err(ApiError::unsupported("persistent_profiles"));
        }
        // Counted and reserved while holding the count of creations: two
        // creations that race cannot both take the last place, under the
        // runtime's limit or the tenant's quota.
        let reservation = {
            let mut creating = self.creating.lock().unwrap();
            let (live, tenant_live) = {
                let sessions = self.sessions.read().unwrap();
                let mut live = 0;
                let mut tenant_live = 0;
                for s in sessions.values() {
                    if s.inner.lock().unwrap().lifecycle != Lifecycle::Deleted {
                        live += 1;
                        if s.tenant == p.tenant {
                            tenant_live += 1;
                        }
                    }
                }
                (live, tenant_live)
            };
            // The tenant's own quota first: it is the cause the tenant can act
            // on, and reporting it says nothing of other tenants' sessions.
            let quota = self.cfg.tenant_quota(&p.tenant);
            let tenant_pending = creating.get(&p.tenant).copied().unwrap_or(0);
            if tenant_live + tenant_pending >= quota {
                return Err(ApiError::new(
                    ErrorCode::ResourceExhausted,
                    "this tenant is at its session quota",
                )
                .with_detail(json!({ "limit": "tenant_sessions", "max": quota })));
            }
            let pending: usize = creating.values().sum();
            if live + pending >= self.cfg.max_sessions {
                return Err(ApiError::new(
                    ErrorCode::ResourceExhausted,
                    "the runtime is at its session limit",
                )
                .with_detail(json!({ "limit": "sessions", "max": self.cfg.max_sessions })));
            }
            *creating.entry(p.tenant.clone()).or_insert(0) += 1;
            Reservation {
                rt: self,
                tenant: p.tenant.clone(),
                held: true,
            }
        };
        let id = SessionId::from_body(&util::random_id_body());
        let dir = self.cfg.state_dir.join("sessions").join(id.as_str());
        if let Err(e) = create_private_dir(&dir).and_then(|()| util::sync_dir(&dir)) {
            tracing::error!(error = %e, "could not create a session directory");
            let _ = std::fs::remove_dir_all(&dir);
            return Err(not_durable());
        }
        let session = self.make_session(
            id.clone(),
            p.tenant.clone(),
            p.application.clone(),
            util::now_rfc3339(),
            req.profile,
            req.viewport,
            req.network,
            req.label,
            req.locale,
            dir.clone(),
            Inner {
                control: Control::new(),
                lifecycle: Lifecycle::Created,
                idempotency: Store::new(1_000),
                restarts: 0,
                restart_times: Vec::new(),
                last_agent: None,
                last_url: None,
                input_seq: HashMap::new(),
            },
        );
        let session = match session {
            Ok(s) => s,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&dir);
                return Err(e);
            }
        };
        if session.persist(&session.inner.lock().unwrap()).is_err() {
            // Never shown to anyone: a session whose state is not on disk
            // would vanish at the next start.
            let _ = std::fs::remove_dir_all(&dir);
            let _ = util::sync_dir(&dir);
            return Err(not_durable());
        }
        reservation.insert(id.clone(), session.clone());
        if req.open {
            if let Err(e) = self.open_browser(&session).await {
                self.audit(
                    p,
                    Some(&id),
                    "create_session",
                    e.code.as_str(),
                    None,
                    Target::default(),
                );
                return Err(e);
            }
        }
        Ok(session.info(&self.engine.info()))
    }

    /// The session's egress proxy: in a network namespace of its own when
    /// the runtime is configured for that.
    async fn start_egress(&self, s: &Arc<Session>) -> std::io::Result<Egress> {
        let Some(helper) = self.cfg.network_helper.clone() else {
            return Egress::start(s.policy.clone(), self.cfg.egress_connections).await;
        };
        let mut net = tokio::task::spawn_blocking(move || SessionNet::create(&helper))
            .await
            .map_err(std::io::Error::other)??;
        let listener = net
            .take_listener()
            .ok_or_else(|| std::io::Error::other("the namespace has no proxy socket"))?;
        Egress::serve(
            listener,
            s.policy.clone(),
            self.cfg.egress_connections,
            Some(Arc::new(net)),
        )
    }

    /// Start the session's browser behind its own egress proxy.
    async fn open_browser(self: &Arc<Self>, s: &Arc<Session>) -> Result<(), ApiError> {
        let _l = s.lifecycle_lock.lock().await;
        if s.inner.lock().unwrap().lifecycle == Lifecycle::Running {
            return Ok(());
        }
        {
            let mut inner = s.inner.lock().unwrap();
            inner.lifecycle = Lifecycle::Starting;
        }
        let egress = match self.start_egress(s).await {
            Ok(e) => Arc::new(e),
            Err(e) => {
                s.inner.lock().unwrap().lifecycle = Lifecycle::Closed;
                return Err(ApiError::new(
                    ErrorCode::Internal,
                    format!("egress proxy: {e}"),
                ));
            }
        };
        create_private_dir(&s.profile_dir())
            .map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?;
        let started = self
            .engine
            .start(StartSpec {
                session: s.id.clone(),
                profile_dir: s.profile_dir(),
                viewport: s.viewport,
                locale: s.locale.clone(),
                proxy: egress.addr,
                network: egress.network.clone(),
            })
            .await;
        let page = match started {
            Ok(p) => p,
            Err(e) => {
                let mut inner = s.inner.lock().unwrap();
                inner.lifecycle = Lifecycle::Closed;
                // A failure marks the session; the start's own error stands.
                let _ = s.persist(&inner);
                return Err(e);
            }
        };
        // Where an operator (and `tests/browser.rs`) finds the session's
        // processes, whatever the engine.
        if let Some(g) = page.process_group() {
            let _ = util::write_atomic(&s.dir.join("engine.pgid"), g.to_string().as_bytes());
        }
        *s.egress.lock().unwrap() = Some(egress);
        *s.page.write().unwrap() = Some(page.clone());
        s.closing.store(false, Ordering::SeqCst);
        let generation = s.generation.fetch_add(1, Ordering::SeqCst) + 1;
        {
            let mut inner = s.inner.lock().unwrap();
            inner.lifecycle = Lifecycle::Running;
            // A failure marks the session; callers acting for a client report
            // it (`s.durable()`), the crash handler carries on.
            let _ = s.persist(&inner);
        }
        // Watch for the browser going away.
        let rt = self.clone();
        let watched = s.clone();
        tokio::spawn(async move {
            page.exited().await;
            if watched.generation.load(Ordering::SeqCst) == generation
                && !watched.closing.load(Ordering::SeqCst)
            {
                rt.on_crash(&watched, generation).await;
            }
        });
        Ok(())
    }

    /// The browser died without being asked to. Control pauses with no
    /// holder; anything in flight is of unknown outcome; the browser restarts
    /// on a blank page unless it has been restarting too often.
    fn on_crash<'a>(
        self: &'a Arc<Self>,
        s: &'a Arc<Session>,
        generation: u64,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
        // Boxed: restarting opens the browser, whose watcher calls this.
        Box::pin(self.on_crash_inner(s, generation))
    }

    async fn on_crash_inner(self: &Arc<Self>, s: &Arc<Session>, generation: u64) {
        let now = util::unix_ms();
        let give_up = {
            let mut inner = s.inner.lock().unwrap();
            inner.lifecycle = Lifecycle::Crashed;
            let _ = inner
                .control
                .apply(&Caller::System, Command::Recovered, None);
            inner.idempotency.recover(now);
            let window = self.cfg.restart_window.as_millis() as u64;
            inner
                .restart_times
                .retain(|t| now.saturating_sub(*t) < window);
            inner.restart_times.push(now);
            let give_up = inner.restart_times.len() as u32 > self.cfg.restart_limit;
            if give_up {
                inner.lifecycle = Lifecycle::Failed;
                let _ = inner.control.apply(&Caller::System, Command::Fail, None);
            }
            let _ = s.persist(&inner);
            let _ = s.control_events.send(inner.control.view());
            give_up
        };
        s.revoke_streams(|_| true, "the browser crashed");
        if let Some(page) = s.page.write().unwrap().take() {
            tokio::spawn(async move { page.close().await });
        }
        *s.egress.lock().unwrap() = None;
        let system = Principal {
            tenant: s.tenant.clone(),
            application: s.application.clone(),
            caller: Caller::System,
            scopes: Default::default(),
            sessions: None,
            credential: String::new(),
        };
        self.audit(
            &system,
            Some(&s.id),
            "browser_crashed",
            if give_up { "failed" } else { "restarting" },
            None,
            Target::default(),
        );
        if give_up || s.generation.load(Ordering::SeqCst) != generation {
            return;
        }
        match self.open_browser(s).await {
            Ok(()) => {
                let mut inner = s.inner.lock().unwrap();
                inner.restarts += 1;
                let _ = s.persist(&inner);
            }
            Err(e) => {
                tracing::error!(session = %s.id, error = %e, "restart after crash failed");
                let mut inner = s.inner.lock().unwrap();
                inner.lifecycle = Lifecycle::Failed;
                let _ = inner.control.apply(&Caller::System, Command::Fail, None);
                let _ = s.persist(&inner);
            }
        }
    }

    /// Stop the browser on purpose.
    async fn stop_browser(&self, s: &Arc<Session>) {
        let _l = s.lifecycle_lock.lock().await;
        s.closing.store(true, Ordering::SeqCst);
        s.generation.fetch_add(1, Ordering::SeqCst);
        let page = s.page.write().unwrap().take();
        if let Some(page) = page {
            if let Ok(snap) = page.snapshot().await {
                s.inner.lock().unwrap().last_url = snap.url.filter(|u| u.starts_with("http"));
            }
            page.close().await;
        }
        let _ = std::fs::remove_file(s.dir.join("engine.pgid"));
        *s.egress.lock().unwrap() = None;
    }

    fn resource_usage(&self, p: &Principal) -> ResourceUsage {
        let sessions: Vec<Arc<Session>> = self
            .sessions
            .read()
            .unwrap()
            .values()
            .filter(|s| s.tenant == p.tenant)
            .cloned()
            .collect();
        ResourceUsage {
            sessions: sessions
                .iter()
                .map(|s| {
                    let pgid = s
                        .page
                        .read()
                        .unwrap()
                        .as_ref()
                        .and_then(|p| p.process_group());
                    let u = pgid.map(crate::procs::group_usage).unwrap_or_default();
                    SessionResources {
                        session: s.id.clone(),
                        processes: u.processes,
                        pss_kib: u.pss_kib,
                        rss_kib: u.rss_kib,
                        cpu_ms: u.cpu_ms,
                        profile_bytes: dir_size(&s.profile_dir()),
                    }
                })
                .collect(),
            host_memory_available_kib: std::fs::read_to_string("/proc/meminfo").ok().and_then(
                |m| {
                    m.lines()
                        .find(|l| l.starts_with("MemAvailable:"))
                        .and_then(|l| l.split_whitespace().nth(1))
                        .and_then(|v| v.parse().ok())
                },
            ),
        }
    }

    fn page_state(&self, s: &Session, snap: crate::engine::Snapshot) -> PageState {
        PageState {
            tab: snap.tab,
            origin: snap.origin,
            url: snap.url,
            title: snap.title,
            revision: snap.revision,
            load_state: snap.load_state,
            focused: snap.focused,
            control: s.inner.lock().unwrap().control.view(),
        }
    }

    /// Run an observation: allowed at the start, and still allowed — with
    /// nothing changed in between — when the answer is ready, or withheld.
    async fn observe<T, F, Fut>(&self, p: &Principal, s: &Arc<Session>, f: F) -> Result<T, ApiError>
    where
        F: FnOnce(Arc<dyn Page>) -> Fut,
        Fut: std::future::Future<Output = Result<T, ApiError>>,
    {
        let ticket = s
            .inner
            .lock()
            .unwrap()
            .control
            .observation_ticket(&p.caller)?;
        let page = s.page()?;
        let result = f(page).await?;
        if !self.auth.still_valid(p) {
            return Err(ApiError::new(
                ErrorCode::Unauthenticated,
                "the credential was revoked",
            ));
        }
        s.inner.lock().unwrap().control.deliver(&p.caller, ticket)?;
        Ok(result)
    }

    /// Run input: one at a time per session, with the fence checked before
    /// every dispatch.
    async fn input<T, F, Fut>(
        &self,
        p: &Principal,
        s: &Arc<Session>,
        epoch: Epoch,
        f: F,
    ) -> Result<T, ApiError>
    where
        F: FnOnce(Arc<dyn Page>, Arc<dyn Fn() -> Result<(), ApiError> + Send + Sync>) -> Fut,
        Fut: std::future::Future<Output = Result<T, ApiError>>,
    {
        s.inner
            .lock()
            .unwrap()
            .control
            .check_input(&p.caller, epoch)?;
        let page = s.page()?;
        let _one_at_a_time = s.input.lock().await;
        let session = s.clone();
        let principal = p.clone();
        let auth = self.auth.clone();
        let fence: Arc<dyn Fn() -> Result<(), ApiError> + Send + Sync> = Arc::new(move || {
            if !auth.still_valid(&principal) {
                return Err(ApiError::new(
                    ErrorCode::Unauthenticated,
                    "the credential was revoked",
                ));
            }
            let inner = session.inner.lock().unwrap();
            inner.control.check_input(&principal.caller, epoch)?;
            if inner.lifecycle != Lifecycle::Running {
                return Err(ApiError::new(
                    ErrorCode::SessionUnavailable,
                    "the session's browser is not running",
                ));
            }
            Ok(())
        });
        fence()?;
        f(page, fence).await
    }

    async fn transition(
        &self,
        p: &Principal,
        s: &Arc<Session>,
        command: Command,
        expected: Option<Epoch>,
    ) -> Result<ControlChange, ApiError> {
        let gate = s.gate.write().await;
        let applied = {
            let mut inner = s.inner.lock().unwrap();
            let mut control = inner.control.clone();
            control
                .apply(&p.caller, command.clone(), expected)
                .and_then(|t| {
                    let last_agent = match &command {
                        Command::AssignAgent { agent } => Some(agent.clone()),
                        Command::AcceptOffer => match &p.caller {
                            Caller::Agent(a) => Some(a.clone()),
                            _ => inner.last_agent.clone(),
                        },
                        _ => inner.last_agent.clone(),
                    };
                    let durable = if grants_authority(&command) {
                        // Recorded before it takes effect: a grant the disk
                        // does not hold is never made.
                        let mut state = s.snapshot(&inner);
                        state.control = control.clone();
                        state.last_agent = last_agent.clone();
                        s.write_state(&state).map_err(|_| not_durable())?;
                        inner.control = control;
                        inner.last_agent = last_agent;
                        true
                    } else {
                        // Taking authority away is never held up by storage.
                        // If the runtime stops before this is recorded, the
                        // session restarts from its last recorded state,
                        // paused with no holder.
                        inner.control = control;
                        inner.last_agent = last_agent;
                        s.persist(&inner).is_ok()
                    };
                    Ok((t, inner.control.view(), durable))
                })
        };
        let (t, view, durable) = match applied {
            Ok(a) => a,
            Err(e) => {
                drop(gate);
                self.audit(
                    p,
                    Some(&s.id),
                    "control",
                    e.code.as_str(),
                    None,
                    Target {
                        transition: Some(command_name(&command)),
                        ..Default::default()
                    },
                );
                return Err(e);
            }
        };
        // The barrier: before this returns, no agent or application stream
        // remains open and none can send another frame (they check under the
        // gate, which is held until here).
        if t.effects.revoke_agent_observation || view.private {
            s.revoke_streams(
                |c| !c.is_human(),
                if view.private {
                    "private mode"
                } else {
                    "observation revoked"
                },
            );
        }
        drop(gate);
        let _ = s.control_events.send(view.clone());
        self.audit(
            p,
            Some(&s.id),
            "control",
            "ok",
            Some(view.epoch),
            Target {
                transition: Some(format!(
                    "{:?}->{:?} by {}",
                    t.from,
                    t.to,
                    command_name(&command)
                )),
                ..Default::default()
            },
        );
        Ok(ControlChange {
            from: t.from,
            control: view,
            by: p.caller.clone(),
            durable,
        })
    }

    async fn session_op(
        self: &Arc<Self>,
        p: &Principal,
        spec: &'static OperationSpec,
        s: &Arc<Session>,
        id_of: impl Fn(&str) -> Option<String>,
        body: &Value,
        deadline: Duration,
    ) -> Result<(u16, Value), ApiError> {
        let engine = self.engine.info();
        let done = |v: Result<Value, ApiError>| v.map(|v| (200u16, v));
        if spec.authority == Authority::Input {
            // Every input-bearing body names its epoch; refuse early if not.
            epoch_of(body)?;
        }
        match spec.name {
            "get_session" => done(ok(s.info(&engine))),
            "get_session_status" => {
                let inner = s.inner.lock().unwrap();
                done(ok(SessionStatus {
                    session: s.id.clone(),
                    lifecycle: inner.lifecycle,
                    control: inner.control.view(),
                    browser_alive: s.page.read().unwrap().is_some()
                        && inner.lifecycle == Lifecycle::Running,
                    restarts: inner.restarts,
                    state_durable: s.durable(),
                }))
            }
            "open_session" => {
                let lifecycle = s.inner.lock().unwrap().lifecycle;
                match lifecycle {
                    Lifecycle::Created | Lifecycle::Closed => {}
                    Lifecycle::Running => return done(ok(s.info(&engine))),
                    other => {
                        return Err(ApiError::new(
                            ErrorCode::ControlConflict,
                            format!("cannot open a session that is {other:?}"),
                        ))
                    }
                }
                self.open_browser(s).await?;
                if !s.durable() {
                    return Err(unrecorded());
                }
                done(ok(s.info(&engine)))
            }
            "suspend_session" => {
                let req: SuspendSession = parse(body)?;
                self.suspend(p, s, req.mode).await?;
                done(ok(s.info(&engine)))
            }
            "resume_session" | "restore_session" => {
                let lifecycle = s.inner.lock().unwrap().lifecycle;
                match (spec.name, lifecycle) {
                    ("resume_session", Lifecycle::Frozen) => {
                        let pgid = s
                            .page
                            .read()
                            .unwrap()
                            .as_ref()
                            .and_then(|p| p.process_group());
                        if let Some(g) = pgid {
                            crate::procs::kill_group(g, libc::SIGCONT);
                        }
                        let mut inner = s.inner.lock().unwrap();
                        inner.lifecycle = Lifecycle::Running;
                        s.persist(&inner).map_err(|_| unrecorded())?;
                    }
                    ("resume_session", Lifecycle::Hibernated)
                    | (
                        "restore_session",
                        Lifecycle::Closed | Lifecycle::Hibernated | Lifecycle::Crashed,
                    ) => {
                        if spec.name == "restore_session" && s.profile != ProfileKind::Persistent {
                            return Err(ApiError::new(
                                ErrorCode::ControlConflict,
                                "only persistent sessions can be restored",
                            ));
                        }
                        self.open_browser(s).await?;
                        let recorded = {
                            let mut inner = s.inner.lock().unwrap();
                            let _ = inner
                                .control
                                .apply(&Caller::System, Command::Recovered, None);
                            let r = s.persist(&inner);
                            let _ = s.control_events.send(inner.control.view());
                            r
                        };
                        recorded.map_err(|_| unrecorded())?;
                        let last = s.inner.lock().unwrap().last_url.clone();
                        if let Some(u) = last.and_then(|u| url::Url::parse(&u).ok()) {
                            if s.policy.check_url(&u).is_ok() {
                                let page = s.page()?;
                                let _ = page
                                    .navigate(&u, LoadState::DomReady, Duration::from_secs(30))
                                    .await;
                            }
                        }
                    }
                    (_, other) => {
                        return Err(ApiError::new(
                            ErrorCode::ControlConflict,
                            format!("cannot {} a session that is {other:?}", spec.name),
                        ))
                    }
                }
                done(ok(s.info(&engine)))
            }
            "close_session" => {
                self.stop_browser(s).await;
                s.revoke_streams(|_| true, "the session closed");
                {
                    let mut inner = s.inner.lock().unwrap();
                    inner.lifecycle = Lifecycle::Closed;
                    let _ = inner
                        .control
                        .apply(&Caller::System, Command::Recovered, None);
                    let r = s.persist(&inner);
                    let _ = s.control_events.send(inner.control.view());
                    r.map_err(|_| unrecorded())?;
                }
                if s.profile == ProfileKind::Ephemeral {
                    let _ = std::fs::remove_dir_all(s.profile_dir());
                    let _ = std::fs::remove_dir_all(s.dir.join("uploads"));
                }
                done(ok(s.info(&engine)))
            }
            "delete_session" => {
                self.stop_browser(s).await;
                s.revoke_streams(|_| true, "the session was deleted");
                let (records, tombstoned) = {
                    let mut inner = s.inner.lock().unwrap();
                    let _ = inner
                        .control
                        .apply(&Caller::System, Command::Terminate, None);
                    inner.lifecycle = Lifecycle::Deleted;
                    let n = inner.idempotency.len() as u32;
                    inner.idempotency = Store::new(1);
                    // Durable before any file goes, so a crash part-way
                    // finishes the deletion at the next start (`load`). If it
                    // cannot be recorded, the files still go: deleting is never
                    // held up by storage.
                    let tombstoned = s.persist(&inner).is_ok();
                    let _ = s.control_events.send(inner.control.view());
                    (n, tombstoned)
                };
                s.frames.send_replace(None);
                let removed = (std::fs::remove_dir_all(&s.dir).is_ok() || !s.dir.exists())
                    && util::sync_dir(&s.dir).is_ok();
                if !removed && !tombstoned {
                    // Neither the deletion record nor the removal is on disk,
                    // so the session could come back at the next start. It
                    // stays here, deleted and unusable, so delete can be sent
                    // again.
                    return Err(unrecorded());
                }
                self.sessions.write().unwrap().remove(&s.id);
                done(ok(DeletionReport {
                    session: s.id.clone(),
                    profile_removed: removed && !s.profile_dir().exists(),
                    downloads_removed: !s.dir.join("uploads").exists(),
                    media_buffers_dropped: true,
                    idempotency_records_removed: records,
                    audit_retained_days: self.cfg.audit_retained_days,
                }))
            }
            "complete_session" => done(ok(self.transition(p, s, Command::Complete, None).await?)),

            // Navigation.
            "navigate" => {
                let req: Navigate = parse(body)?;
                let url = url::Url::parse(&req.url)
                    .map_err(|_| ApiError::new(ErrorCode::InvalidRequest, "not a valid address"))?;
                if let Err(reason) = s.policy.check_url(&url) {
                    return Err(ApiError::new(ErrorCode::DestinationRefused, reason)
                        .with_detail(json!({ "origin": url.origin().ascii_serialization() })));
                }
                let timeout = req
                    .timeout_ms
                    .map(|t| Duration::from_millis(t as u64))
                    .unwrap_or(deadline)
                    .min(deadline);
                let s2 = s.clone();
                let status = self
                    .input(p, s, req.epoch, |page, _fence| async move {
                        let r = page.navigate(&url, req.wait, timeout).await;
                        match r {
                            Err(e) if e.code == ErrorCode::ActionFailed => {
                                let host = url
                                    .host_str()
                                    .unwrap_or_default()
                                    .trim_start_matches('[')
                                    .trim_end_matches(']')
                                    .to_owned();
                                let refused = s2
                                    .egress
                                    .lock()
                                    .unwrap()
                                    .as_ref()
                                    .map(|e| e.refusals().iter().any(|r| r.host == host))
                                    .unwrap_or(false);
                                if refused {
                                    Err(ApiError::new(
                                        ErrorCode::DestinationRefused,
                                        "the session's network policy refused the destination",
                                    ))
                                } else {
                                    Err(e)
                                }
                            }
                            other => other,
                        }
                    })
                    .await?;
                let page = s.page()?;
                let snap = page.snapshot().await?;
                s.inner.lock().unwrap().last_url =
                    snap.url.clone().filter(|u| u.starts_with("http"));
                done(ok(NavigationResult {
                    state: self.page_state(s, snap),
                    http_status: status,
                }))
            }
            "go_back" | "go_forward" | "reload" => {
                let req: HistoryStep = parse(body)?;
                let name = spec.name;
                self.input(p, s, req.epoch, |page, _| async move {
                    match name {
                        "go_back" => page.history(-1, req.wait, deadline).await,
                        "go_forward" => page.history(1, req.wait, deadline).await,
                        _ => page.reload(req.wait, deadline).await,
                    }
                })
                .await?;
                let snap = s.page()?.snapshot().await?;
                done(ok(NavigationResult {
                    state: self.page_state(s, snap),
                    http_status: None,
                }))
            }
            "list_tabs" => done(ok(TabList {
                tabs: self
                    .observe(p, s, |page| async move { page.tabs().await })
                    .await?,
            })),
            "create_tab" => {
                let req: CreateTab = parse(body)?;
                let url = match &req.url {
                    Some(u) => {
                        let u = url::Url::parse(u).map_err(|_| {
                            ApiError::new(ErrorCode::InvalidRequest, "not a valid address")
                        })?;
                        s.policy
                            .check_url(&u)
                            .map_err(|r| ApiError::new(ErrorCode::DestinationRefused, r))?;
                        Some(u)
                    }
                    None => None,
                };
                self.input(p, s, req.epoch, |page, _| async move {
                    let tab = page.create_tab().await?;
                    if let Some(u) = url {
                        page.navigate(&u, LoadState::DomReady, deadline).await?;
                    }
                    Ok(tab)
                })
                .await?;
                let snap = s.page()?.snapshot().await?;
                Ok((201, ok(self.page_state(s, snap))?))
            }
            "switch_tab" | "close_tab" => {
                let req: EpochOnly = parse(body)?;
                let tab = syndeo_runtime_core::ids::TabId::parse(&id_of("tab").unwrap_or_default())
                    .map_err(|_| ApiError::new(ErrorCode::NotFound, "no such tab"))?;
                let close = spec.name == "close_tab";
                self.input(p, s, req.epoch, |page, _| async move {
                    if close {
                        page.close_tab(&tab).await
                    } else {
                        page.switch_tab(&tab).await
                    }
                })
                .await?;
                done(ok(TabList {
                    tabs: s.page()?.tabs().await?,
                }))
            }
            "get_current_origin" => {
                let snap = self
                    .observe(p, s, |page| async move { page.snapshot().await })
                    .await?;
                done(Ok(
                    json!({ "origin": snap.origin, "revision": snap.revision, "tab": snap.tab }),
                ))
            }

            // Observation.
            "observe_page" => {
                let (snap, elements, fields, text) = self
                    .observe(p, s, |page| async move {
                        let snap = page.snapshot().await?;
                        let elements = page.interactive(200).await?;
                        let fields = page.fields().await?;
                        let text = page.text().await?;
                        Ok((snap, elements, fields, text))
                    })
                    .await?;
                done(ok(Observation {
                    state: self.page_state(s, snap),
                    elements: elements.elements,
                    fields: fields.fields,
                    text,
                }))
            }
            "get_accessibility_tree" => done(ok(self
                .observe(p, s, |page| async move { page.accessibility().await })
                .await?)),
            "get_document_structure" => done(ok(self
                .observe(p, s, |page| async move { page.document().await })
                .await?)),
            "inspect_elements" => {
                let req: InspectElements = parse(body)?;
                done(ok(self
                    .observe(p, s, |page| async move {
                        page.inspect(&req.locator, req.limit).await
                    })
                    .await?))
            }
            "inspect_fields" => done(ok(self
                .observe(p, s, |page| async move { page.fields().await })
                .await?)),
            "get_visible_text" => done(ok(self
                .observe(p, s, |page| async move { page.text().await })
                .await?)),
            "capture_view" => {
                let req: CaptureView = parse(body)?;
                done(ok(self
                    .observe(p, s, |page| async move {
                        page.capture(req.format, req.quality).await
                    })
                    .await?))
            }
            "get_page_state" => {
                let snap = self
                    .observe(p, s, |page| async move { page.snapshot().await })
                    .await?;
                done(ok(self.page_state(s, snap)))
            }
            "read_field" => {
                let req: ElementTarget = parse(body)?;
                done(ok(self
                    .observe(
                        p,
                        s,
                        |page| async move { page.read_field(&req.element).await },
                    )
                    .await?))
            }
            "verify_field" => {
                let req: VerifyField = parse(body)?;
                let element = req.element.clone();
                let (actual, sensitive) = self
                    .observe(p, s, |page| async move { page.raw_field(&element).await })
                    .await?;
                let matches = actual == req.expected;
                done(ok(FieldVerification {
                    element: req.element,
                    matches,
                    actual: crate::engine::redact(actual, sensitive),
                }))
            }
            "wait_for_condition" => {
                let req: WaitFor = parse(body)?;
                let timeout = req
                    .timeout_ms
                    .map(|t| Duration::from_millis(t as u64))
                    .unwrap_or(deadline)
                    .min(deadline);
                let until = tokio::time::Instant::now() + timeout;
                loop {
                    let cond = req.condition.clone();
                    let met = self
                        .observe(p, s, |page| async move {
                            Ok(match &cond {
                                WaitCondition::Load { state } => {
                                    page.snapshot().await?.load_state >= *state
                                }
                                WaitCondition::Element { locator } => {
                                    !page.inspect(locator, 1).await?.elements.is_empty()
                                }
                                WaitCondition::ElementGone { locator } => {
                                    page.inspect(locator, 1).await?.elements.is_empty()
                                }
                                WaitCondition::Text { contains } => {
                                    page.text().await?.text.contains(contains.as_str())
                                }
                                WaitCondition::Origin { origin } => {
                                    page.snapshot().await?.origin.as_deref()
                                        == Some(origin.as_str())
                                }
                            })
                        })
                        .await?;
                    if met {
                        let snap = s.page()?.snapshot().await?;
                        return done(ok(self.page_state(s, snap)));
                    }
                    if tokio::time::Instant::now() >= until {
                        return Err(ApiError::new(
                            ErrorCode::Timeout,
                            "the condition was not met in time",
                        ));
                    }
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }

            // Interaction.
            "click" | "check" | "uncheck" | "focus" => {
                let req: Click = parse(body)?;
                let name = spec.name;
                let el = req.element.clone();
                self.input(p, s, req.epoch, |page, fence| async move {
                    match name {
                        "click" => page.click(&el, &*fence).await,
                        "check" => page.set_checked(&el, true, &*fence).await,
                        "uncheck" => page.set_checked(&el, false, &*fence).await,
                        _ => page.focus(&el, &*fence).await,
                    }
                })
                .await?;
                self.action_result(s).await
            }
            "type" => {
                let req: TypeText = parse(body)?;
                if req.text.chars().count() > 10_000 {
                    return Err(ApiError::new(
                        ErrorCode::InvalidRequest,
                        "at most 10000 characters per request",
                    ));
                }
                self.input(p, s, req.epoch, |page, fence| async move {
                    page.type_text(&req.element, &req.text, req.replace, &*fence)
                        .await
                })
                .await?;
                self.action_result(s).await
            }
            "select" => {
                let req: Select = parse(body)?;
                self.input(p, s, req.epoch, |page, fence| async move {
                    page.select(&req.element, &req.option, &*fence).await
                })
                .await?;
                self.action_result(s).await
            }
            "scroll" => {
                let req: Scroll = parse(body)?;
                self.input(p, s, req.epoch, |page, fence| async move {
                    page.scroll(req.element.as_ref(), req.dx, req.dy, &*fence)
                        .await
                })
                .await?;
                self.action_result(s).await
            }
            "upload_file" => {
                use base64::Engine as _;
                let req: UploadFile = parse(body)?;
                let data = base64::engine::general_purpose::STANDARD
                    .decode(&req.data)
                    .map_err(|_| ApiError::new(ErrorCode::InvalidRequest, "data must be base64"))?;
                if data.len() > self.cfg.max_upload_bytes {
                    return Err(ApiError::new(
                        ErrorCode::InvalidRequest,
                        "the file is larger than the deployment allows",
                    ));
                }
                self.input(p, s, req.epoch, |page, fence| async move {
                    page.upload(&req.element, &req.file_name, &data, &*fence)
                        .await
                })
                .await?;
                self.action_result(s).await
            }

            // Media and control.
            "start_stream" => {
                let req: StartStream = parse(body)?;
                s.inner.lock().unwrap().control.check_observe(&p.caller)?;
                let page = s.page()?;
                let id = StreamId::from_body(&util::random_id_body());
                let _cast = s.cast.lock().await;
                {
                    let mut streams = s.streams.lock().unwrap();
                    streams.retain(|_, x| x.opened || x.issued.elapsed() < STREAM_TICKET_TTL);
                    if streams.len() >= MAX_STREAMS_PER_SESSION {
                        return Err(ApiError::new(
                            ErrorCode::ResourceExhausted,
                            format!("a session has at most {MAX_STREAMS_PER_SESSION} streams"),
                        ));
                    }
                    streams.insert(
                        id.clone(),
                        StreamSub {
                            caller: p.caller.clone(),
                            credential: p.credential.clone(),
                            revoke: watch::channel(None).0,
                            issued: Instant::now(),
                            opened: false,
                        },
                    );
                }
                if let Err(e) = page
                    .start_screencast(
                        s.frames.clone(),
                        req.max_fps.unwrap_or(10),
                        req.quality.unwrap_or(60),
                    )
                    .await
                {
                    s.streams.lock().unwrap().remove(&id);
                    return Err(e);
                }
                Ok((
                    201,
                    ok(StreamTicket {
                        events_path: format!("/v1/sessions/{}/streams/{}/events", s.id, id),
                        stream: id,
                    })?,
                ))
            }
            "stop_stream" => {
                let id = StreamId::parse(&id_of("stream").unwrap_or_default())
                    .map_err(|_| ApiError::new(ErrorCode::NotFound, "no such stream"))?;
                let removed = {
                    let mut streams = s.streams.lock().unwrap();
                    match streams.get(&id) {
                        Some(sub)
                            if sub.credential == p.credential
                                || p.caller == Caller::Application =>
                        {
                            streams.remove(&id)
                        }
                        _ => None,
                    }
                };
                let sub =
                    removed.ok_or_else(|| ApiError::new(ErrorCode::NotFound, "no such stream"))?;
                sub.revoke.send_replace(Some("stopped".into()));
                s.stop_cast_if_unwatched().await;
                done(Ok(json!({ "stream": id, "stopped": true })))
            }
            "request_control" => {
                let req: RequestControl = parse(body)?;
                let cmd = match req {
                    RequestControl::Take { private } => {
                        if private
                            && !self
                                .engine
                                .capabilities()
                                .contains(&Capability::PrivateMode)
                        {
                            return Err(ApiError::unsupported("private_mode"));
                        }
                        Command::TakeControl { private }
                    }
                    RequestControl::Acknowledge => Command::AcknowledgeIntervention,
                    RequestControl::Intervention { .. } => Command::RequestIntervention,
                };
                done(ok(self.transition(p, s, cmd, None).await?))
            }
            "transfer_control" => {
                let req: TransferControl = parse(body)?;
                let (cmd, expected) = match req {
                    TransferControl::Assign { agent } => (Command::AssignAgent { agent }, None),
                    TransferControl::Offer { agent } => (Command::OfferToAgent { agent }, None),
                    TransferControl::Withdraw => (Command::WithdrawOffer, None),
                    TransferControl::Accept { epoch } => (Command::AcceptOffer, Some(epoch)),
                    TransferControl::Reconnect => (Command::Reconnect, None),
                };
                done(ok(self.transition(p, s, cmd, expected).await?))
            }
            "release_control" => done(ok(self.transition(p, s, Command::Release, None).await?)),
            "pause_execution" => done(ok(self.transition(p, s, Command::Pause, None).await?)),
            "resume_execution" => {
                let agent = s.inner.lock().unwrap().last_agent.clone().ok_or_else(|| {
                    ApiError::new(
                        ErrorCode::ControlConflict,
                        "no agent has held this session; use transfer_control to assign one",
                    )
                })?;
                done(ok(self
                    .transition(p, s, Command::AssignAgent { agent }, None)
                    .await?))
            }
            "enter_private_mode" => done(ok(self
                .transition(p, s, Command::EnterPrivate, None)
                .await?)),
            "exit_private_mode" => done(ok(self
                .transition(p, s, Command::ExitPrivate, None)
                .await?)),
            "allow_agent_observation" => done(ok(self
                .transition(p, s, Command::AllowAgentObservation, None)
                .await?)),
            "send_pointer_input" | "send_keyboard_input" | "send_touch_input" => {
                self.raw_input(p, s, spec.name, body).await
            }
            other => Err(ApiError::unsupported(other)),
        }
    }

    async fn action_result(&self, s: &Arc<Session>) -> Result<(u16, Value), ApiError> {
        // The state after the action is part of the actor's own answer; it is
        // read now, under the same control state the action ran in.
        let snap = s.page()?.snapshot().await?;
        Ok((
            200,
            ok(ActionResult {
                state: self.page_state(s, snap),
                completed: Completion::Done,
            })?,
        ))
    }

    async fn raw_input(
        &self,
        p: &Principal,
        s: &Arc<Session>,
        name: &str,
        body: &Value,
    ) -> Result<(u16, Value), ApiError> {
        let (epoch, seq, viewport) = (
            epoch_of(body)?,
            body.get("seq")
                .and_then(Value::as_u64)
                .ok_or_else(|| ApiError::new(ErrorCode::InvalidRequest, "seq is required"))?,
            body.get("viewport_revision").and_then(Value::as_u64),
        );
        {
            let mut inner = s.inner.lock().unwrap();
            let last = inner.input_seq.entry(p.credential.clone()).or_insert(0);
            if seq <= *last {
                return Err(ApiError::new(
                    ErrorCode::InvalidRequest,
                    "input sequence numbers must increase",
                )
                .with_detail(json!({ "last_seq": *last })));
            }
            *last = seq;
        }
        if let Some(v) = viewport {
            let current = s.page()?.viewport_revision();
            if v != current {
                return Err(ApiError::new(
                    ErrorCode::StaleViewport,
                    "the view changed size; aim at a current frame",
                )
                .with_detail(json!({ "viewport_revision": current })));
            }
        }
        let delivered = match name {
            "send_pointer_input" => {
                let req: PointerInput = parse(body)?;
                self.input(p, s, epoch, |page, fence| async move {
                    page.pointer(&req.events, &*fence).await
                })
                .await?
            }
            "send_keyboard_input" => {
                let req: KeyboardInput = parse(body)?;
                self.input(p, s, epoch, |page, fence| async move {
                    page.keyboard(&req.events, &*fence).await
                })
                .await?
            }
            _ => {
                let req: TouchInput = parse(body)?;
                self.input(p, s, epoch, |page, fence| async move {
                    page.touch(req.kind, &req.points, &*fence).await
                })
                .await?
            }
        };
        Ok((200, ok(InputAccepted { seq, delivered })?))
    }

    async fn suspend(
        &self,
        p: &Principal,
        s: &Arc<Session>,
        mode: SuspendMode,
    ) -> Result<(), ApiError> {
        {
            let inner = s.inner.lock().unwrap();
            if inner.lifecycle != Lifecycle::Running {
                return Err(ApiError::new(
                    ErrorCode::ControlConflict,
                    "only a running session can be suspended",
                ));
            }
            if inner.control.phase() == Phase::HumanControlled {
                return Err(ApiError::new(
                    ErrorCode::ControlConflict,
                    "a person holds control",
                ));
            }
        }
        if s.inner.lock().unwrap().control.phase() == Phase::AgentControlled {
            let app = Principal {
                caller: Caller::Application,
                ..p.clone()
            };
            self.transition(&app, s, Command::Pause, None).await?;
        }
        match mode {
            SuspendMode::Freeze => {
                let pgid = s
                    .page()?
                    .process_group()
                    .ok_or_else(|| ApiError::unsupported("suspension (freeze) for this engine"))?;
                // Wait for any input in progress, then stop the whole tree.
                let _one = s.input.lock().await;
                if !crate::procs::kill_group(pgid, libc::SIGSTOP) {
                    return Err(ApiError::new(
                        ErrorCode::Internal,
                        "could not stop the browser's processes",
                    ));
                }
                let mut inner = s.inner.lock().unwrap();
                inner.lifecycle = Lifecycle::Frozen;
                s.persist(&inner).map_err(|_| unrecorded())?;
            }
            SuspendMode::Hibernate => {
                if s.profile != ProfileKind::Persistent {
                    return Err(ApiError::new(
                        ErrorCode::ControlConflict,
                        "only persistent sessions can hibernate",
                    ));
                }
                self.stop_browser(s).await;
                s.revoke_streams(|_| true, "the session was suspended");
                let mut inner = s.inner.lock().unwrap();
                inner.lifecycle = Lifecycle::Hibernated;
                s.persist(&inner).map_err(|_| unrecorded())?;
            }
        }
        Ok(())
    }

    /// Open an event stream for a subscription made with `start_stream`.
    /// Returns the receiving end of server-sent event chunks.
    pub fn stream_events(
        self: &Arc<Self>,
        p: &Principal,
        session: &str,
        stream: &str,
    ) -> Result<mpsc::Receiver<bytes::Bytes>, ApiError> {
        let s = self.session(p, session)?;
        let id = StreamId::parse(stream)
            .map_err(|_| ApiError::new(ErrorCode::NotFound, "no such stream"))?;
        let mut revoke = {
            let mut streams = s.streams.lock().unwrap();
            let sub = streams
                .get_mut(&id)
                .filter(|sub| sub.credential == p.credential)
                .filter(|sub| sub.opened || sub.issued.elapsed() < STREAM_TICKET_TTL)
                .ok_or_else(|| ApiError::new(ErrorCode::NotFound, "no such stream"))?;
            if sub.opened {
                return Err(ApiError::new(
                    ErrorCode::InvalidRequest,
                    "the stream is already open: a ticket opens one connection",
                ));
            }
            sub.opened = true;
            sub.revoke.subscribe()
        };
        s.inner.lock().unwrap().control.check_observe(&p.caller)?;
        let (tx, rx) = mpsc::channel::<bytes::Bytes>(4);
        let rt = self.clone();
        let p = p.clone();
        tokio::spawn(async move {
            let mut frames = s.frames.subscribe();
            let mut control = s.control_events.subscribe();
            let event = |m: &StreamMessage| {
                bytes::Bytes::from(format!("data: {}\n\n", serde_json::to_string(m).unwrap()))
            };
            let view = s.inner.lock().unwrap().control.view();
            let _ = tx.try_send(event(&StreamMessage::Control { control: view }));
            let mut disconnected = false;
            let mut heartbeat = tokio::time::interval(Duration::from_secs(5));
            loop {
                tokio::select! {
                    changed = frames.changed() => {
                        if changed.is_err() { break; }
                        let frame = frames.borrow_and_update().clone();
                        let Some(f) = frame else { continue };
                        let _gate = s.gate.read().await;
                        // The session's end is `ended` for every subscriber,
                        // whoever may no longer observe after it.
                        if s.has_ended() {
                            let _ = tx.try_send(event(&StreamMessage::Ended));
                            break;
                        }
                        if !s.observation_allowed(&p.caller) || revoke.borrow().is_some() || !rt.auth.still_valid(&p) {
                            let _ = tx.try_send(event(&StreamMessage::Revoked { reason: "observation is not allowed now".into() }));
                            break;
                        }
                        let m = StreamMessage::Frame {
                            seq: f.seq, viewport_revision: f.viewport_revision, width: f.width, height: f.height,
                            format: f.format, data: (*f.data).clone(),
                        };
                        if let Err(mpsc::error::TrySendError::Closed(_)) = tx.try_send(event(&m)) {
                            disconnected = true;
                            break;
                        }
                    }
                    v = control.recv() => {
                        match v {
                            Ok(view) => {
                                if view.phase.is_terminal() || s.has_ended() {
                                    let _ = tx.try_send(event(&StreamMessage::Ended));
                                    break;
                                }
                                if !s.observation_allowed(&p.caller) {
                                    let _ = tx.try_send(event(&StreamMessage::Revoked { reason: "observation is not allowed now".into() }));
                                    break;
                                }
                                let _ = tx.try_send(event(&StreamMessage::Control { control: view }));
                            }
                            Err(broadcast::error::RecvError::Lagged(_)) => {}
                            Err(_) => break,
                        }
                    }
                    _ = revoke.changed() => {
                        let reason = revoke.borrow().clone().unwrap_or_default();
                        let _ = tx.try_send(event(&StreamMessage::Revoked { reason }));
                        break;
                    }
                    _ = heartbeat.tick() => {
                        if let Err(mpsc::error::TrySendError::Closed(_)) = tx.try_send(bytes::Bytes::from_static(b": keepalive\n\n")) {
                            disconnected = true;
                            break;
                        }
                    }
                    _ = tx.closed() => { disconnected = true; break; }
                }
            }
            let remaining = {
                let mut streams = s.streams.lock().unwrap();
                streams.remove(&id);
                streams
                    .values()
                    .filter(|x| x.caller == p.caller && x.opened)
                    .count()
            };
            s.stop_cast_if_unwatched().await;
            // The holder's last connection dropped: nobody gains control by it.
            if disconnected && remaining == 0 {
                if let Caller::Agent(a) | Caller::Human(a) = &p.caller {
                    let holds = s.inner.lock().unwrap().control.holder() == Some(&p.caller);
                    if holds {
                        let system = Principal {
                            caller: Caller::System,
                            ..p.clone()
                        };
                        let _ = rt
                            .transition(
                                &system,
                                &s,
                                Command::ConnectionLost { actor: a.clone() },
                                None,
                            )
                            .await;
                    }
                }
            }
        });
        Ok(rx)
    }

    /// For tests: the session's directory.
    pub fn session_dir(&self, id: &SessionId) -> Option<PathBuf> {
        self.sessions.read().unwrap().get(id).map(|s| s.dir.clone())
    }

    /// Stop every browser (runtime shutdown).
    pub async fn shutdown(&self) {
        let sessions: Vec<Arc<Session>> = self.sessions.read().unwrap().values().cloned().collect();
        for s in sessions {
            self.stop_browser(&s).await;
            let mut inner = s.inner.lock().unwrap();
            if inner.lifecycle == Lifecycle::Running || inner.lifecycle == Lifecycle::Frozen {
                inner.lifecycle = Lifecycle::Closed;
            }
            // Nothing to tell anyone at shutdown; the next start reads the
            // last recorded state, which comes back closed and paused anyway.
            let _ = s.persist(&inner);
        }
    }
}

fn command_name(c: &Command) -> String {
    serde_json::to_value(c)
        .ok()
        .and_then(|v| v.get("command").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_default()
}

/// The audit target of a request: never text, values or full addresses.
fn redacted_target(op: &str, body: &Value) -> Target {
    let mut t = Target::default();
    if let Some(e) = body.get("element").and_then(Value::as_str) {
        t.element = Some(e.to_owned());
    }
    if op == "navigate" || op == "create_tab" {
        if let Some(u) = body
            .get("url")
            .and_then(Value::as_str)
            .and_then(|u| url::Url::parse(u).ok())
        {
            t.origin = Some(u.origin().ascii_serialization());
        }
    }
    if op == "type" {
        t.text_length = body
            .get("text")
            .and_then(Value::as_str)
            .map(|s| s.chars().count());
    }
    t
}
