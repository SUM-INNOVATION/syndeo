//! Every operation of API v1, and the rules for each, in one table.
//!
//! The server dispatches from this table, the SDKs and the mock provider read
//! it, and `docs/runtime/api.md` is rendered from it (a test fails when the
//! document and the table disagree). An operation that is not in the table
//! does not exist; one that is in the table but the engine cannot do answers
//! `unsupported_capability`.

use crate::{ApiVersion, API_VERSION};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Session,
    Navigation,
    Observation,
    Interaction,
    RemoteControl,
    Runtime,
}

/// Who may call. Applications hold application credentials; agents and
/// people hold actor tokens the application obtained for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CallerKind {
    Application,
    Agent,
    Human,
}

/// What the session's control state must allow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Authority {
    /// No session involved.
    None,
    /// The caller's tenant owns the session; control state is not consulted
    /// (metadata only, never page content).
    Owner,
    /// Page content leaves the runtime: `Control::check_observe` at admission
    /// and `Control::deliver` before the answer is sent.
    Observe,
    /// Input reaches the page: the caller must hold control at the epoch it
    /// sends, checked at admission and again immediately before each
    /// dispatch to the engine.
    Input,
    /// A control transition: `Control::apply`.
    Control,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Keyed {
    /// No side effects; no key.
    No,
    /// A key is accepted and honoured.
    Optional,
    /// Consequential: refused without a key.
    Required,
}

/// How cancellation (control change, client cancel, timeout) applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Cancel {
    /// A read: abandoned at any point, nothing to undo.
    Anytime,
    /// Several dispatches (characters typed, scroll steps): the fence is
    /// checked between steps; a stop part-way reports what was delivered.
    BetweenSteps,
    /// One dispatch: cancellable until dispatched; after that the effect may
    /// have happened and the result is `outcome_unknown` if not observed.
    UntilDispatch,
    /// Runtime-side lifecycle work that completes or rolls back.
    Atomic,
}

/// What a client may do if it gets no answer at all (connection lost).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportRetry {
    /// Safe to send again.
    Safe,
    /// Send again with the same idempotency key only; the server replays or
    /// reports `operation_in_progress` / `outcome_unknown`.
    SameKey,
    /// Read the session's state first; then decide.
    CheckState,
}

/// What is recorded in the audit log.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Audit {
    /// Nothing beyond request metrics.
    None,
    /// Who, which session, which operation, outcome. No content.
    Access,
    /// Access plus the redacted action target (element reference, origin
    /// only for URLs, text length only for typed text).
    Action,
    /// The control transition: from, to, epoch, by whom.
    Transition,
    /// Session lifecycle with configuration (no secrets).
    Lifecycle,
}

/// Engine or deployment capabilities an operation depends on.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    PersistentProfiles,
    Suspension,
    Restore,
    Tabs,
    AccessibilityTree,
    DocumentStructure,
    CaptureView,
    Streaming,
    PointerInput,
    KeyboardInput,
    TouchInput,
    ImeComposition,
    FileUpload,
    FieldReadback,
    PrivateMode,
    ResourceAccounting,
}

impl Capability {
    pub const ALL: &'static [Capability] = &[
        Capability::PersistentProfiles,
        Capability::Suspension,
        Capability::Restore,
        Capability::Tabs,
        Capability::AccessibilityTree,
        Capability::DocumentStructure,
        Capability::CaptureView,
        Capability::Streaming,
        Capability::PointerInput,
        Capability::KeyboardInput,
        Capability::TouchInput,
        Capability::ImeComposition,
        Capability::FileUpload,
        Capability::FieldReadback,
        Capability::PrivateMode,
        Capability::ResourceAccounting,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Capability::PersistentProfiles => "persistent_profiles",
            Capability::Suspension => "suspension",
            Capability::Restore => "restore",
            Capability::Tabs => "tabs",
            Capability::AccessibilityTree => "accessibility_tree",
            Capability::DocumentStructure => "document_structure",
            Capability::CaptureView => "capture_view",
            Capability::Streaming => "streaming",
            Capability::PointerInput => "pointer_input",
            Capability::KeyboardInput => "keyboard_input",
            Capability::TouchInput => "touch_input",
            Capability::ImeComposition => "ime_composition",
            Capability::FileUpload => "file_upload",
            Capability::FieldReadback => "field_readback",
            Capability::PrivateMode => "private_mode",
            Capability::ResourceAccounting => "resource_accounting",
        }
    }
}

/// The rules for one operation.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct OperationSpec {
    pub name: &'static str,
    pub method: &'static str,
    /// Path template; `{session}`, `{tab}` and `{stream}` are identifiers.
    pub path: &'static str,
    pub category: Category,
    pub scope: &'static str,
    pub callers: &'static [CallerKind],
    pub authority: Authority,
    pub keyed: Keyed,
    /// Default deadline; a request may ask for less, never more than
    /// `max_timeout_ms`.
    pub timeout_ms: u32,
    pub max_timeout_ms: u32,
    pub cancel: Cancel,
    pub transport_retry: TransportRetry,
    pub audit: Audit,
    pub capability: Option<Capability>,
    pub since: ApiVersion,
    pub summary: &'static str,
}

use Authority as Au;
use CallerKind::{Agent as Ag, Application as App, Human as Hu};
use Capability as Cap;

const ALL_CALLERS: &[CallerKind] = &[App, Ag, Hu];
const APP: &[CallerKind] = &[App];
const ACTORS: &[CallerKind] = &[Ag, Hu];
const DRIVERS: &[CallerKind] = &[Ag, Hu];
const VIEWERS: &[CallerKind] = &[App, Ag, Hu];

// One positional row per operation keeps the table readable as a table.
#[allow(clippy::too_many_arguments)]
const fn op(
    name: &'static str,
    method: &'static str,
    path: &'static str,
    category: Category,
    scope: &'static str,
    callers: &'static [CallerKind],
    authority: Authority,
    keyed: Keyed,
    timeout_ms: u32,
    cancel: Cancel,
    transport_retry: TransportRetry,
    audit: Audit,
    capability: Option<Capability>,
    summary: &'static str,
) -> OperationSpec {
    OperationSpec {
        name,
        method,
        path,
        category,
        scope,
        callers,
        authority,
        keyed,
        timeout_ms,
        max_timeout_ms: if timeout_ms > 60_000 {
            timeout_ms
        } else {
            60_000
        },
        cancel,
        transport_retry,
        audit,
        capability,
        since: API_VERSION,
        summary,
    }
}

use Cancel::*;
use Category::*;
use Keyed::*;
use TransportRetry::*;

pub const OPERATIONS: &[OperationSpec] = &[
    // Session lifecycle: applications only. Agents and people never create or
    // delete sessions.
    op("capabilities", "GET", "/v1/capabilities", Session, "runtime:read", ALL_CALLERS, Au::None, No, 2_000, Anytime, Safe, Audit::None, None,
        "API versions, operations, and this runtime's engine capabilities"),
    op("create_session", "POST", "/v1/sessions", Session, "sessions:write", APP, Au::None, Required, 30_000, Atomic, SameKey, Audit::Lifecycle, None,
        "Create a session (ephemeral or persistent profile) owned by the caller's tenant"),
    op("get_session", "GET", "/v1/sessions/{session}", Session, "sessions:read", VIEWERS, Au::Owner, No, 2_000, Anytime, Safe, Audit::Access, None,
        "A session's configuration, lifecycle state and control state"),
    op("list_sessions", "GET", "/v1/sessions", Session, "sessions:read", APP, Au::None, No, 5_000, Anytime, Safe, Audit::Access, None,
        "The caller tenant's sessions"),
    op("open_session", "POST", "/v1/sessions/{session}/open", Session, "sessions:write", APP, Au::Owner, Optional, 30_000, Atomic, CheckState, Audit::Lifecycle, None,
        "Start the session's browser; control starts paused"),
    op("suspend_session", "POST", "/v1/sessions/{session}/suspend", Session, "sessions:write", APP, Au::Owner, Optional, 30_000, Atomic, CheckState, Audit::Lifecycle, Some(Cap::Suspension),
        "Freeze the browser (memory kept) or hibernate it (profile kept, process stopped)"),
    op("resume_session", "POST", "/v1/sessions/{session}/resume", Session, "sessions:write", APP, Au::Owner, Optional, 30_000, Atomic, CheckState, Audit::Lifecycle, Some(Cap::Suspension),
        "Thaw or reopen a suspended session; control comes back paused"),
    op("restore_session", "POST", "/v1/sessions/{session}/restore", Session, "sessions:write", APP, Au::Owner, Optional, 60_000, Atomic, CheckState, Audit::Lifecycle, Some(Cap::Restore),
        "Reopen a persistent session's profile and recorded tabs after a crash or restart; control comes back paused with no holder"),
    op("close_session", "POST", "/v1/sessions/{session}/close", Session, "sessions:write", APP, Au::Owner, Optional, 30_000, Atomic, CheckState, Audit::Lifecycle, None,
        "Stop the browser; an ephemeral profile is deleted, a persistent one kept"),
    op("delete_session", "DELETE", "/v1/sessions/{session}", Session, "sessions:write", APP, Au::Owner, Optional, 60_000, Atomic, CheckState, Audit::Lifecycle, None,
        "Stop the browser and delete the profile, downloads, buffers and records per the retention policy"),
    op("complete_session", "POST", "/v1/sessions/{session}/complete", Session, "sessions:write", APP, Au::Control, Optional, 5_000, Atomic, CheckState, Audit::Transition, None,
        "Mark the task done; no further input is accepted"),

    // Navigation: input authority, because a navigation acts on the web.
    op("navigate", "POST", "/v1/sessions/{session}/navigate", Navigation, "browser:navigate", DRIVERS, Au::Input, Required, 30_000, UntilDispatch, SameKey, Audit::Action, None,
        "Load an address in the active tab (http/https only, subject to the network policy)"),
    op("go_back", "POST", "/v1/sessions/{session}/back", Navigation, "browser:navigate", DRIVERS, Au::Input, Required, 30_000, UntilDispatch, SameKey, Audit::Action, None,
        "History back in the active tab"),
    op("go_forward", "POST", "/v1/sessions/{session}/forward", Navigation, "browser:navigate", DRIVERS, Au::Input, Required, 30_000, UntilDispatch, SameKey, Audit::Action, None,
        "History forward in the active tab"),
    op("reload", "POST", "/v1/sessions/{session}/reload", Navigation, "browser:navigate", DRIVERS, Au::Input, Required, 30_000, UntilDispatch, SameKey, Audit::Action, None,
        "Reload the active tab (may resubmit; consequential)"),
    op("list_tabs", "GET", "/v1/sessions/{session}/tabs", Navigation, "browser:observe", VIEWERS, Au::Observe, No, 5_000, Anytime, Safe, Audit::Access, Some(Cap::Tabs),
        "The session's tabs: ids, titles, origins, which is active"),
    op("create_tab", "POST", "/v1/sessions/{session}/tabs", Navigation, "browser:navigate", DRIVERS, Au::Input, Required, 30_000, UntilDispatch, SameKey, Audit::Action, Some(Cap::Tabs),
        "Open a tab, optionally at an address"),
    op("switch_tab", "POST", "/v1/sessions/{session}/tabs/{tab}/activate", Navigation, "browser:navigate", DRIVERS, Au::Input, Optional, 5_000, UntilDispatch, SameKey, Audit::Action, Some(Cap::Tabs),
        "Make a tab the active one"),
    op("close_tab", "DELETE", "/v1/sessions/{session}/tabs/{tab}", Navigation, "browser:navigate", DRIVERS, Au::Input, Required, 10_000, UntilDispatch, SameKey, Audit::Action, Some(Cap::Tabs),
        "Close a tab"),
    op("get_current_origin", "GET", "/v1/sessions/{session}/origin", Navigation, "browser:observe", VIEWERS, Au::Observe, No, 2_000, Anytime, Safe, Audit::Access, None,
        "The active tab's origin and document revision"),

    // Observation: page content leaves the runtime.
    op("observe_page", "POST", "/v1/sessions/{session}/observe", Observation, "browser:observe", VIEWERS, Au::Observe, No, 10_000, Anytime, Safe, Audit::Access, None,
        "A combined observation: state, interactive elements with references, visible text"),
    op("get_accessibility_tree", "GET", "/v1/sessions/{session}/accessibility", Observation, "browser:observe", VIEWERS, Au::Observe, No, 10_000, Anytime, Safe, Audit::Access, Some(Cap::AccessibilityTree),
        "The accessibility tree of the active tab"),
    op("get_document_structure", "GET", "/v1/sessions/{session}/document", Observation, "browser:observe", VIEWERS, Au::Observe, No, 10_000, Anytime, Safe, Audit::Access, Some(Cap::DocumentStructure),
        "Headings, landmarks, forms and links, with element references"),
    op("inspect_elements", "POST", "/v1/sessions/{session}/elements/inspect", Observation, "browser:observe", VIEWERS, Au::Observe, No, 10_000, Anytime, Safe, Audit::Access, None,
        "Find elements by role, label, text or CSS selector; returns references"),
    op("inspect_fields", "GET", "/v1/sessions/{session}/fields", Observation, "browser:observe", VIEWERS, Au::Observe, No, 10_000, Anytime, Safe, Audit::Access, Some(Cap::FieldReadback),
        "Form fields with labels, types and current values (sensitive values redacted)"),
    op("get_visible_text", "GET", "/v1/sessions/{session}/text", Observation, "browser:observe", VIEWERS, Au::Observe, No, 10_000, Anytime, Safe, Audit::Access, None,
        "The rendered text of the active tab"),
    op("capture_view", "POST", "/v1/sessions/{session}/capture", Observation, "browser:observe", VIEWERS, Au::Observe, No, 10_000, Anytime, Safe, Audit::Access, Some(Cap::CaptureView),
        "One image of the active tab's viewport"),
    op("get_page_state", "GET", "/v1/sessions/{session}/state", Observation, "browser:observe", VIEWERS, Au::Observe, No, 5_000, Anytime, Safe, Audit::Access, None,
        "Origin, address, title, document revision, load state, focused element, control epoch — what an agent verifies before resuming"),

    // Interaction: input authority, fenced per dispatch.
    op("click", "POST", "/v1/sessions/{session}/click", Interaction, "browser:interact", DRIVERS, Au::Input, Required, 10_000, UntilDispatch, SameKey, Audit::Action, Some(Cap::PointerInput),
        "Click an element by reference"),
    op("focus", "POST", "/v1/sessions/{session}/focus", Interaction, "browser:interact", DRIVERS, Au::Input, Optional, 5_000, UntilDispatch, SameKey, Audit::Action, None,
        "Focus an element by reference"),
    op("type", "POST", "/v1/sessions/{session}/type", Interaction, "browser:interact", DRIVERS, Au::Input, Required, 30_000, BetweenSteps, SameKey, Audit::Action, Some(Cap::KeyboardInput),
        "Type text into an element; audited by length, never content"),
    op("select", "POST", "/v1/sessions/{session}/select", Interaction, "browser:interact", DRIVERS, Au::Input, Required, 10_000, UntilDispatch, SameKey, Audit::Action, None,
        "Choose an option of a select element by value or label"),
    op("scroll", "POST", "/v1/sessions/{session}/scroll", Interaction, "browser:interact", DRIVERS, Au::Input, Optional, 10_000, BetweenSteps, SameKey, Audit::Action, Some(Cap::PointerInput),
        "Scroll the page or an element"),
    op("check", "POST", "/v1/sessions/{session}/check", Interaction, "browser:interact", DRIVERS, Au::Input, Required, 10_000, UntilDispatch, SameKey, Audit::Action, Some(Cap::PointerInput),
        "Make a checkbox or radio checked (no-op if already)"),
    op("uncheck", "POST", "/v1/sessions/{session}/uncheck", Interaction, "browser:interact", DRIVERS, Au::Input, Required, 10_000, UntilDispatch, SameKey, Audit::Action, Some(Cap::PointerInput),
        "Make a checkbox unchecked (no-op if already)"),
    op("upload_file", "POST", "/v1/sessions/{session}/upload", Interaction, "browser:interact", DRIVERS, Au::Input, Required, 60_000, UntilDispatch, SameKey, Audit::Action, Some(Cap::FileUpload),
        "Attach a file the caller supplies to a file input; never a host path"),
    op("read_field", "POST", "/v1/sessions/{session}/fields/read", Interaction, "browser:observe", VIEWERS, Au::Observe, No, 5_000, Anytime, Safe, Audit::Access, Some(Cap::FieldReadback),
        "The control's live value / checked / selected state from the engine, not the attribute"),
    op("verify_field", "POST", "/v1/sessions/{session}/fields/verify", Interaction, "browser:observe", VIEWERS, Au::Observe, No, 5_000, Anytime, Safe, Audit::Access, Some(Cap::FieldReadback),
        "Compare a field's live value with an expected value; the answer is match or mismatch"),
    op("wait_for_condition", "POST", "/v1/sessions/{session}/wait", Interaction, "browser:observe", VIEWERS, Au::Observe, No, 30_000, Anytime, Safe, Audit::Access, None,
        "Wait for load, an element, text, or an origin, up to a deadline"),

    // Remote control and media.
    op("start_stream", "POST", "/v1/sessions/{session}/streams", RemoteControl, "media:view", VIEWERS, Au::Observe, No, 10_000, Anytime, Safe, Audit::Access, Some(Cap::Streaming),
        "Subscribe to the live view; returns a stream id and a one-time socket ticket"),
    op("stop_stream", "DELETE", "/v1/sessions/{session}/streams/{stream}", RemoteControl, "media:view", VIEWERS, Au::Owner, No, 5_000, Anytime, Safe, Audit::Access, Some(Cap::Streaming),
        "End a subscription"),
    op("stream_events", "GET", "/v1/sessions/{session}/streams/{stream}/events", RemoteControl, "media:view", VIEWERS, Au::Observe, No, 3_600_000, Anytime, Safe, Audit::Access, Some(Cap::Streaming),
        "The subscription's server-sent events: frames, control changes, revocation; closed at once for agents and applications when private mode begins"),
    op("request_control", "POST", "/v1/sessions/{session}/control/request", RemoteControl, "control", ACTORS, Au::Control, No, 5_000, Atomic, CheckState, Audit::Transition, None,
        "A person takes control (optionally private), or acknowledges a request; an agent asks for a person"),
    op("transfer_control", "POST", "/v1/sessions/{session}/control/transfer", RemoteControl, "control", ALL_CALLERS, Au::Control, No, 5_000, Atomic, CheckState, Audit::Transition, None,
        "Application assigns a fresh session to an agent; a person offers or withdraws; an agent accepts at a verified epoch"),
    op("release_control", "POST", "/v1/sessions/{session}/control/release", RemoteControl, "control", ACTORS, Au::Control, No, 5_000, Atomic, CheckState, Audit::Transition, None,
        "The holder gives control up; nobody holds it afterwards"),
    op("pause_execution", "POST", "/v1/sessions/{session}/control/pause", RemoteControl, "control", &[App, Ag], Au::Control, No, 5_000, Atomic, CheckState, Audit::Transition, None,
        "Stop agent work; never takes control from a person"),
    op("resume_execution", "POST", "/v1/sessions/{session}/control/resume", RemoteControl, "control", APP, Au::Control, No, 5_000, Atomic, CheckState, Audit::Transition, None,
        "Give a paused session back to its agent — only if no person was involved since; otherwise a person must offer"),
    op("enter_private_mode", "POST", "/v1/sessions/{session}/control/private", RemoteControl, "control", &[Hu], Au::Control, No, 5_000, Atomic, CheckState, Audit::Transition, Some(Cap::PrivateMode),
        "The controlling person hides the session from agents and applications; acknowledged only after revocation completes"),
    op("exit_private_mode", "DELETE", "/v1/sessions/{session}/control/private", RemoteControl, "control", &[Hu], Au::Control, No, 5_000, Atomic, CheckState, Audit::Transition, Some(Cap::PrivateMode),
        "Leave private mode; agent observation stays revoked"),
    op("allow_agent_observation", "POST", "/v1/sessions/{session}/control/observation", RemoteControl, "control", &[Hu], Au::Control, No, 5_000, Atomic, CheckState, Audit::Transition, Some(Cap::PrivateMode),
        "The controlling person lets agents observe again"),
    op("send_pointer_input", "POST", "/v1/sessions/{session}/input/pointer", RemoteControl, "browser:interact", DRIVERS, Au::Input, Optional, 2_000, UntilDispatch, SameKey, Audit::None, Some(Cap::PointerInput),
        "Raw pointer events in stream coordinates, with the frame's viewport revision"),
    op("send_keyboard_input", "POST", "/v1/sessions/{session}/input/keyboard", RemoteControl, "browser:interact", DRIVERS, Au::Input, Optional, 2_000, BetweenSteps, SameKey, Audit::None, Some(Cap::KeyboardInput),
        "Raw key events and IME composition; never logged"),
    op("send_touch_input", "POST", "/v1/sessions/{session}/input/touch", RemoteControl, "browser:interact", DRIVERS, Au::Input, Optional, 2_000, UntilDispatch, SameKey, Audit::None, Some(Cap::TouchInput),
        "Raw touch events in stream coordinates"),

    // Runtime management.
    op("get_health", "GET", "/v1/health", Runtime, "", ALL_CALLERS, Au::None, No, 1_000, Anytime, Safe, Audit::None, None,
        "Liveness and readiness, with no tenant data; the only unauthenticated operation"),
    op("get_resource_usage", "GET", "/v1/runtime/resources", Runtime, "runtime:read", APP, Au::None, No, 5_000, Anytime, Safe, Audit::None, Some(Cap::ResourceAccounting),
        "Per-session memory, CPU, processes and storage for the caller's tenant; host totals for operators"),
    op("get_session_status", "GET", "/v1/sessions/{session}/status", Runtime, "sessions:read", VIEWERS, Au::Owner, No, 2_000, Anytime, Safe, Audit::None, None,
        "Lifecycle state, health of the browser process, control phase and epoch"),
    op("get_runtime_version", "GET", "/v1/runtime/version", Runtime, "runtime:read", ALL_CALLERS, Au::None, No, 1_000, Anytime, Safe, Audit::None, None,
        "Runtime, API and engine versions"),
    op("get_supported_capabilities", "GET", "/v1/runtime/capabilities", Runtime, "runtime:read", ALL_CALLERS, Au::None, No, 1_000, Anytime, Safe, Audit::None, None,
        "The engine capabilities this deployment offers"),

    // Delegation: an application obtains tokens for the agents and people
    // acting through it. The runtime never sees the people's own credentials.
    op("issue_actor_token", "POST", "/v1/actors/tokens", Runtime, "actors:write", APP, Au::None, No, 5_000, Anytime, Safe, Audit::Lifecycle, None,
        "Mint a short-lived token for an agent or a person, scoped to the application's tenant, chosen sessions and a subset of its scopes"),
    op("revoke_actor", "DELETE", "/v1/actors/{actor}/tokens", Runtime, "actors:write", APP, Au::None, No, 5_000, Atomic, CheckState, Audit::Lifecycle, None,
        "Revoke every token of an actor at once; requests in flight with them are refused at their next fence"),
];

/// Find an operation by name.
pub fn by_name(name: &str) -> Option<&'static OperationSpec> {
    OPERATIONS.iter().find(|o| o.name == name)
}

/// Match a method and concrete path against the table. Returns the operation
/// and the identifiers bound in the path.
pub fn route(
    method: &str,
    path: &str,
) -> Option<(&'static OperationSpec, Vec<(&'static str, String)>)> {
    let segs: Vec<&str> = path.trim_end_matches('/').split('/').collect();
    'ops: for spec in OPERATIONS {
        if spec.method != method {
            continue;
        }
        let tmpl: Vec<&str> = spec.path.split('/').collect();
        if tmpl.len() != segs.len() {
            continue;
        }
        let mut bound = Vec::new();
        for (t, s) in tmpl.iter().zip(&segs) {
            if let Some(name) = t.strip_prefix('{').and_then(|t| t.strip_suffix('}')) {
                if s.is_empty() {
                    continue 'ops;
                }
                bound.push((name, (*s).to_owned()));
            } else if t != s {
                continue 'ops;
            }
        }
        return Some((spec, bound));
    }
    None
}

/// Render the table as the Markdown in `docs/runtime/api.md`'s operation
/// section.
pub fn render_markdown() -> String {
    let mut out = String::new();
    out.push_str("| Operation | Method and path | Callers | Scope | Authority | Idempotency key | Timeout (default/max) | Cancellation | If no answer arrives | Audit | Capability |\n");
    out.push_str("|---|---|---|---|---|---|---|---|---|---|---|\n");
    for o in OPERATIONS {
        let callers: Vec<&str> = o
            .callers
            .iter()
            .map(|c| match c {
                CallerKind::Application => "application",
                CallerKind::Agent => "agent",
                CallerKind::Human => "human",
            })
            .collect();
        let s = |v: &dyn erased::AsSnake| v.snake();
        out.push_str(&format!(
            "| `{}` | `{} {}` | {} | {} | {} | {} | {}/{} ms | {} | {} | {} | {} |\n",
            o.name,
            o.method,
            o.path,
            callers.join(", "),
            if o.scope.is_empty() { "—" } else { o.scope },
            s(&o.authority),
            s(&o.keyed),
            o.timeout_ms,
            o.max_timeout_ms,
            s(&o.cancel),
            s(&o.transport_retry),
            s(&o.audit),
            o.capability.map(|c| c.as_str()).unwrap_or("—"),
        ));
    }
    out
}

mod erased {
    pub trait AsSnake {
        fn snake(&self) -> String;
    }
    impl<T: serde::Serialize> AsSnake for T {
        fn snake(&self) -> String {
            match serde_json::to_value(self) {
                Ok(serde_json::Value::String(s)) => s,
                other => format!("{other:?}"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_operation_the_directive_names_is_in_the_table() {
        let required = [
            "capabilities",
            "create_session",
            "get_session",
            "list_sessions",
            "open_session",
            "suspend_session",
            "resume_session",
            "restore_session",
            "close_session",
            "delete_session",
            "navigate",
            "go_back",
            "go_forward",
            "reload",
            "list_tabs",
            "create_tab",
            "switch_tab",
            "close_tab",
            "get_current_origin",
            "observe_page",
            "get_accessibility_tree",
            "get_document_structure",
            "inspect_elements",
            "inspect_fields",
            "get_visible_text",
            "capture_view",
            "get_page_state",
            "click",
            "focus",
            "type",
            "select",
            "scroll",
            "check",
            "uncheck",
            "upload_file",
            "read_field",
            "verify_field",
            "wait_for_condition",
            "start_stream",
            "stop_stream",
            "request_control",
            "transfer_control",
            "release_control",
            "pause_execution",
            "resume_execution",
            "send_pointer_input",
            "send_keyboard_input",
            "send_touch_input",
            "get_health",
            "get_resource_usage",
            "get_session_status",
            "get_runtime_version",
            "get_supported_capabilities",
        ];
        for name in required {
            assert!(by_name(name).is_some(), "missing {name}");
        }
    }

    #[test]
    fn names_and_routes_are_unique_and_routable() {
        let mut names = HashSet::new();
        let mut routes = HashSet::new();
        for o in OPERATIONS {
            assert!(names.insert(o.name), "duplicate {}", o.name);
            assert!(
                routes.insert((o.method, o.path)),
                "duplicate route {} {}",
                o.method,
                o.path
            );
            let concrete = o
                .path
                .replace("{session}", "ses_a1")
                .replace("{tab}", "tab_b2")
                .replace("{stream}", "str_c3")
                .replace("{actor}", "act_d4");
            let (found, _) =
                route(o.method, &concrete).unwrap_or_else(|| panic!("{} unroutable", o.name));
            assert_eq!(found.name, o.name);
        }
    }

    #[test]
    fn the_rules_are_consistent() {
        for o in OPERATIONS {
            assert!(!o.callers.is_empty(), "{}", o.name);
            // Anything that sends input to the page is fenced by control and
            // may only be done by an actor holding it.
            if o.authority == Authority::Input {
                assert!(
                    !o.callers.contains(&CallerKind::Application),
                    "{}: applications never drive pages",
                    o.name
                );
                assert_ne!(o.keyed, Keyed::No, "{}: input takes a key", o.name);
                assert_eq!(o.transport_retry, TransportRetry::SameKey, "{}", o.name);
            }
            // Consequential operations are never blindly retryable.
            if o.keyed == Keyed::Required {
                assert_ne!(o.transport_retry, TransportRetry::Safe, "{}", o.name);
            }
            // Only reads may be retried without a key.
            if o.transport_retry == TransportRetry::Safe {
                assert!(matches!(o.cancel, Cancel::Anytime), "{}", o.name);
            }
            // Page content only leaves through observation authority.
            if o.category == Category::Observation {
                assert_eq!(o.authority, Authority::Observe, "{}", o.name);
            }
            if o.authority == Authority::Control {
                assert_eq!(o.audit, Audit::Transition, "{}", o.name);
            }
            assert!(o.timeout_ms <= o.max_timeout_ms);
            assert!(o.path.starts_with("/v1/"));
            assert_eq!(o.scope.is_empty(), o.name == "get_health", "{}", o.name);
        }
    }

    #[test]
    fn routing_binds_identifiers_and_refuses_unknown_paths() {
        let (o, b) = route("POST", "/v1/sessions/ses_x/tabs/tab_y/activate").unwrap();
        assert_eq!(o.name, "switch_tab");
        assert_eq!(
            b,
            vec![
                ("session", "ses_x".to_string()),
                ("tab", "tab_y".to_string())
            ]
        );
        assert!(
            route("POST", "/v1/sessions/ses_x/evaluate").is_none(),
            "no arbitrary script endpoint"
        );
        assert!(route("GET", "/v1/sessions//tabs").is_none());
        assert!(route("PUT", "/v1/sessions").is_none());
    }

    /// docs/runtime/api.md carries the rendered tables between markers; this
    /// fails when either side changes without the other.
    #[test]
    fn the_api_document_matches_the_tables() {
        let doc_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/runtime/api.md");
        let mut doc = std::fs::read_to_string(doc_path).expect("docs/runtime/api.md");
        let mut stale = Vec::new();
        for (section, source, rendered) in [
            ("operations", "ops.rs", render_markdown()),
            ("errors", "error.rs", crate::error::render_markdown()),
        ] {
            let begin = format!(
                "<!-- {section}:begin (generated from crates/syndeo-runtime-core/src/{source}) -->\n"
            );
            let end = format!("<!-- {section}:end -->");
            let start = doc.find(&begin).expect("begin marker") + begin.len();
            let stop = doc.find(&end).expect("end marker");
            if doc[start..stop] != rendered {
                stale.push(section);
                doc = format!("{}{}{}", &doc[..start], rendered, &doc[stop..]);
            }
        }
        if !stale.is_empty() {
            if std::env::var_os("SYNDEO_BLESS").is_some() {
                std::fs::write(doc_path, doc).unwrap();
            } else {
                panic!(
                    "docs/runtime/api.md is out of date in {stale:?}; rerun with SYNDEO_BLESS=1"
                );
            }
        }
    }
}
