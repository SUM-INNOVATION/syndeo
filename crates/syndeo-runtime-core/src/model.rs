//! Request and response bodies of API v1.
//!
//! Unknown fields are refused (`deny_unknown_fields`) on requests, so a client
//! that believes it is setting something the server does not know hears about
//! it instead of being silently ignored.

use crate::control::{Caller, ControlView, Phase};
use crate::ids::{ActorId, DocRevision, ElementRef, Epoch, SessionId, StreamId, TabId};
use crate::ops::Capability;
use crate::ApiVersion;
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------- sessions

/// Where a session's browser profile lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileKind {
    /// Deleted when the session closes.
    Ephemeral,
    /// Kept across close, suspend and restore until the session is deleted.
    Persistent,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Viewport {
    pub width: u32,
    pub height: u32,
    /// Device pixels per CSS pixel, 1.0 to 3.0.
    #[serde(default = "one")]
    pub scale: f32,
}

fn one() -> f32 {
    1.0
}

impl Default for Viewport {
    fn default() -> Self {
        Viewport {
            width: 1280,
            height: 800,
            scale: 1.0,
        }
    }
}

impl Viewport {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(200..=3840).contains(&self.width) || !(200..=2160).contains(&self.height) {
            return Err("viewport must be 200-3840 by 200-2160");
        }
        if !(1.0..=3.0).contains(&self.scale) {
            return Err("viewport scale must be 1.0-3.0");
        }
        Ok(())
    }
}

/// Which destinations a session's browser may reach. Enforced in the runtime's
/// egress proxy for every request the browser makes, whoever holds control.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetworkPolicy {
    /// Origins (`https://example.com`, `https://*.example.com`) the browser
    /// may load. Empty means: any public address. Private, loopback and
    /// link-local addresses are refused unless the operator allowed them for
    /// the deployment.
    #[serde(default)]
    pub allow_origins: Vec<String>,
    /// Origins refused even if allowed above.
    #[serde(default)]
    pub deny_origins: Vec<String>,
    /// Whether file downloads are kept (in the session's own directory) or
    /// refused.
    #[serde(default)]
    pub downloads: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateSession {
    pub profile: ProfileKind,
    #[serde(default)]
    pub viewport: Viewport,
    #[serde(default)]
    pub network: NetworkPolicy,
    /// A label for the application's own use; never interpreted.
    #[serde(default)]
    pub label: Option<String>,
    /// BCP 47 language tag for the browser, e.g. `en-US`.
    #[serde(default)]
    pub locale: Option<String>,
    /// Seconds without any API activity after which the runtime suspends the
    /// session (hibernates a persistent one, closes an ephemeral one).
    #[serde(default)]
    pub idle_timeout_s: Option<u32>,
    /// Start the browser at once (the default) rather than on `open_session`.
    #[serde(default = "yes")]
    pub open: bool,
}

fn yes() -> bool {
    true
}

/// A session's lifecycle, separate from who controls it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lifecycle {
    /// Created, browser not started.
    Created,
    Starting,
    Running,
    /// Processes stopped with SIGSTOP; memory kept.
    Frozen,
    /// Browser stopped; persistent profile kept on disk.
    Hibernated,
    /// The browser exited unexpectedly; the runtime is deciding whether to
    /// restart it.
    Crashed,
    /// Browser stopped. Ephemeral data deleted; persistent profile kept.
    Closed,
    /// The browser kept crashing and the runtime stopped restarting it.
    Failed,
    /// Everything deleted per the retention policy.
    Deleted,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionInfo {
    pub id: SessionId,
    pub profile: ProfileKind,
    pub lifecycle: Lifecycle,
    pub control: ControlView,
    pub viewport: Viewport,
    pub network: NetworkPolicy,
    pub label: Option<String>,
    /// RFC 3339.
    pub created_at: String,
    pub engine: EngineInfo,
    /// The browser has restarted after crashes this many times.
    pub restarts: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineInfo {
    /// The engine's name; `mock` is the deterministic test provider, never a
    /// browser.
    pub name: String,
    pub version: String,
    /// Whether the engine's own sandbox is verified active for this session.
    pub sandboxed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionList {
    pub sessions: Vec<SessionInfo>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuspendMode {
    /// Keep memory; stop scheduling (fast resume, memory not freed).
    Freeze,
    /// Stop the browser; keep the profile (persistent sessions only).
    Hibernate,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuspendSession {
    pub mode: SuspendMode,
}

/// What `delete_session` removed, so the retention behaviour is checkable.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeletionReport {
    pub session: SessionId,
    pub profile_removed: bool,
    pub downloads_removed: bool,
    pub media_buffers_dropped: bool,
    pub idempotency_records_removed: u32,
    /// Audit records are kept (they hold no page content); this says for how
    /// long.
    pub audit_retained_days: u32,
}

// ---------------------------------------------------------------- navigation

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LoadState {
    /// The navigation was committed (the new document exists).
    Committed,
    /// `DOMContentLoaded`.
    #[default]
    DomReady,
    /// `load`.
    Loaded,
}

/// Every input-bearing request carries the control epoch the caller acted on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Navigate {
    pub epoch: Epoch,
    pub url: String,
    #[serde(default)]
    pub wait: LoadState,
    #[serde(default)]
    pub timeout_ms: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryStep {
    pub epoch: Epoch,
    #[serde(default)]
    pub wait: LoadState,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateTab {
    pub epoch: Epoch,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EpochOnly {
    pub epoch: Epoch,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TabInfo {
    pub id: TabId,
    pub origin: Option<String>,
    pub title: String,
    pub active: bool,
    pub revision: DocRevision,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TabList {
    pub tabs: Vec<TabInfo>,
}

/// The state an agent checks before acting, and above all before accepting
/// control back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PageState {
    pub tab: TabId,
    /// `scheme://host[:port]`; `null` for about:blank and opaque origins.
    pub origin: Option<String>,
    /// The full address, unless the page is in a sensitive state where only
    /// the origin is reported.
    pub url: Option<String>,
    pub title: String,
    pub revision: DocRevision,
    pub load_state: LoadState,
    /// The focused element, if it is interactive.
    pub focused: Option<ElementRef>,
    pub control: ControlView,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NavigationResult {
    pub state: PageState,
    /// The HTTP status of the main document, when there was one.
    pub http_status: Option<u16>,
}

// ---------------------------------------------------------------- observation

/// How to find elements. Exactly one of the fields.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub enum Locator {
    /// Accessible role and, optionally, name (`{"role": ["textbox", "Email"]}`).
    Role(String, Option<String>),
    /// A form control by its label text.
    Label(String),
    /// Elements whose visible text contains this.
    Text(String),
    /// A CSS selector, evaluated in the page; no script.
    Css(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InspectElements {
    pub locator: Locator,
    #[serde(default = "twenty")]
    pub limit: u32,
}

fn twenty() -> u32 {
    20
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ElementInfo {
    pub element: ElementRef,
    pub tag: String,
    pub role: Option<String>,
    pub name: Option<String>,
    pub visible: bool,
    pub enabled: bool,
    /// CSS-pixel rectangle in the viewport, when laid out.
    pub rect: Option<Rect>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ElementList {
    pub revision: DocRevision,
    pub elements: Vec<ElementInfo>,
}

/// A form field's value as observed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum FieldValue {
    Text(String),
    Checked(bool),
    Selected(Vec<String>),
    /// Password, one-time-code and payment fields: never reported. Use
    /// `verify_field` to compare.
    Redacted {
        length: u32,
    },
    Files(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldInfo {
    pub element: ElementRef,
    pub label: Option<String>,
    pub name: Option<String>,
    /// The control type (`text`, `email`, `password`, `checkbox`, `select`…).
    pub kind: String,
    pub value: FieldValue,
    pub required: bool,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldList {
    pub revision: DocRevision,
    pub fields: Vec<FieldInfo>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElementTarget {
    pub element: ElementRef,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerifyField {
    pub element: ElementRef,
    pub expected: FieldValue,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldVerification {
    pub element: ElementRef,
    pub matches: bool,
    /// The value that was read, unless the field is sensitive.
    pub actual: FieldValue,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VisibleText {
    pub revision: DocRevision,
    pub text: String,
    pub truncated: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptureView {
    #[serde(default)]
    pub format: ImageFormat,
    /// JPEG quality 1-100.
    #[serde(default)]
    pub quality: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ImageFormat {
    #[default]
    Png,
    Jpeg,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Capture {
    pub revision: DocRevision,
    pub format: ImageFormat,
    pub width: u32,
    pub height: u32,
    /// Base64.
    pub data: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Observation {
    pub state: PageState,
    pub elements: Vec<ElementInfo>,
    pub fields: Vec<FieldInfo>,
    pub text: VisibleText,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AxNode {
    pub role: String,
    pub name: Option<String>,
    pub element: Option<ElementRef>,
    pub children: Vec<AxNode>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AccessibilityTree {
    pub revision: DocRevision,
    pub root: AxNode,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DocumentStructure {
    pub revision: DocRevision,
    pub headings: Vec<ElementInfo>,
    pub landmarks: Vec<ElementInfo>,
    pub forms: Vec<ElementInfo>,
    pub links: Vec<ElementInfo>,
}

// ---------------------------------------------------------------- interaction

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Click {
    pub epoch: Epoch,
    pub element: ElementRef,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeText {
    pub epoch: Epoch,
    pub element: ElementRef,
    pub text: String,
    /// Clear the field first.
    #[serde(default)]
    pub replace: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub enum OptionChoice {
    Value(String),
    Label(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Select {
    pub epoch: Epoch,
    pub element: ElementRef,
    pub option: OptionChoice,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scroll {
    pub epoch: Epoch,
    /// Scroll this element into view, or by `dy` if absent.
    #[serde(default)]
    pub element: Option<ElementRef>,
    #[serde(default)]
    pub dx: f64,
    #[serde(default)]
    pub dy: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Focus {
    pub epoch: Epoch,
    pub element: ElementRef,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UploadFile {
    pub epoch: Epoch,
    pub element: ElementRef,
    pub file_name: String,
    /// Base64; at most the deployment's upload limit.
    pub data: String,
}

/// What an input operation did. For multi-step operations stopped part-way,
/// `completed` says how far it got.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActionResult {
    pub state: PageState,
    pub completed: Completion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Completion {
    Done,
    /// Stopped by a control change or cancellation after `steps_done` of
    /// `steps_total` steps were delivered to the page.
    Partial {
        steps_done: u32,
        steps_total: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case", tag = "until")]
pub enum WaitCondition {
    Load { state: LoadState },
    Element { locator: Locator },
    ElementGone { locator: Locator },
    Text { contains: String },
    Origin { origin: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaitFor {
    pub condition: WaitCondition,
    #[serde(default)]
    pub timeout_ms: Option<u32>,
}

// ---------------------------------------------------------------- control and media

/// Body of `request_control`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case", tag = "action")]
pub enum RequestControl {
    /// A person takes control now.
    Take {
        #[serde(default)]
        private: bool,
    },
    /// A person has seen an intervention request.
    Acknowledge,
    /// An agent (or the application) asks for a person.
    Intervention {
        /// Shown to the person; never page content the agent may not see.
        #[serde(default)]
        reason: Option<String>,
    },
}

/// Body of `transfer_control`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case", tag = "action")]
pub enum TransferControl {
    /// The application gives a paused, never-intervened session to an agent.
    Assign {
        agent: ActorId,
    },
    /// A person offers control to an agent.
    Offer {
        agent: ActorId,
    },
    Withdraw,
    /// The offered agent accepts, at the epoch it verified the page at.
    Accept {
        epoch: Epoch,
    },
    /// The disconnected holder resumes.
    Reconnect,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ControlChange {
    pub from: Phase,
    pub control: ControlView,
    pub by: Caller,
    /// Whether the new control state is on disk. A change that takes
    /// authority away (a takeover, private mode, a pause) applies at once
    /// even when the runtime cannot record it, and says so here; if the
    /// runtime then stops before recording it, the session restarts from its
    /// last recorded state, paused with no holder. A change that grants
    /// authority is refused instead (`state_not_durable`).
    #[serde(default = "recorded")]
    pub durable: bool,
}

fn recorded() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartStream {
    #[serde(default)]
    pub max_fps: Option<u8>,
    #[serde(default)]
    pub quality: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StreamTicket {
    pub stream: StreamId,
    /// Path of the event stream (same host, same bearer token):
    /// `GET /v1/sessions/{session}/streams/{stream}/events`, answered as
    /// `text/event-stream` (WHATWG server-sent events), one
    /// [`StreamMessage`] per event. Input goes through the `send_*_input`
    /// operations.
    pub events_path: String,
}

/// One event on a stream (server to client). Frames are latest-wins: a
/// slow subscriber skips frames rather than buffering them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StreamMessage {
    Frame {
        seq: u64,
        /// Changes when the page's size or scale changes; input must carry
        /// the viewport revision of the frame it was aimed at.
        viewport_revision: u64,
        width: u32,
        height: u32,
        format: ImageFormat,
        data: String,
    },
    Control {
        control: ControlView,
    },
    /// Media for this subscriber stopped (private mode, permission change).
    Revoked {
        reason: String,
    },
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PointerKind {
    Move,
    Down,
    Up,
    Wheel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Button {
    None,
    Left,
    Middle,
    Right,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PointerEvent {
    pub kind: PointerKind,
    /// In CSS pixels of the frame identified by `viewport_revision`.
    pub x: f64,
    pub y: f64,
    #[serde(default = "no_button")]
    pub button: Button,
    #[serde(default)]
    pub click_count: u8,
    #[serde(default)]
    pub delta_x: f64,
    #[serde(default)]
    pub delta_y: f64,
    #[serde(default)]
    pub modifiers: u8,
}

fn no_button() -> Button {
    Button::None
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PointerInput {
    pub epoch: Epoch,
    pub viewport_revision: u64,
    /// Client sequence number; the server refuses out-of-order input.
    pub seq: u64,
    pub events: Vec<PointerEvent>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "snake_case")]
pub enum KeyEvent {
    Down {
        key: String,
        code: String,
        #[serde(default)]
        modifiers: u8,
    },
    Up {
        key: String,
        code: String,
        #[serde(default)]
        modifiers: u8,
    },
    /// Committed text (after IME composition, or pasted by the person).
    Text { text: String },
    /// IME composition in progress.
    Compose {
        text: String,
        selection_start: u32,
        selection_end: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyboardInput {
    pub epoch: Epoch,
    pub seq: u64,
    pub events: Vec<KeyEvent>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TouchPoint {
    pub id: u32,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TouchKind {
    Start,
    Move,
    End,
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TouchInput {
    pub epoch: Epoch,
    pub viewport_revision: u64,
    pub seq: u64,
    pub kind: TouchKind,
    pub points: Vec<TouchPoint>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InputAccepted {
    pub seq: u64,
    pub delivered: u32,
}

// ---------------------------------------------------------------- runtime

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorKind {
    Agent,
    Human,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IssueActorToken {
    pub kind: ActorKind,
    pub actor: ActorId,
    /// A subset of the application's own scopes.
    pub scopes: Vec<String>,
    /// Restrict the token to these sessions (all of the tenant's if absent).
    #[serde(default)]
    pub sessions: Option<Vec<SessionId>>,
    /// Lifetime in seconds, at most the deployment's maximum.
    pub ttl_s: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActorToken {
    /// Shown once; the runtime keeps only its SHA-256.
    pub token: String,
    pub actor: ActorId,
    pub kind: ActorKind,
    pub expires_in_s: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Revoked {
    pub actor: ActorId,
    pub tokens_revoked: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Capabilities {
    pub api_versions: Vec<ApiVersion>,
    pub runtime_version: String,
    pub engine: EngineInfo,
    pub capabilities: Vec<Capability>,
    /// Operations of this API version that this runtime answers with
    /// `unsupported_capability`, because their capability is missing.
    pub unsupported_operations: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Health {
    pub live: bool,
    pub ready: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionResources {
    pub session: SessionId,
    pub processes: u32,
    /// Proportional set size, summed over the session's processes, in KiB.
    /// `None` where the platform cannot measure it.
    pub pss_kib: Option<u64>,
    pub rss_kib: u64,
    pub cpu_ms: u64,
    pub profile_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResourceUsage {
    pub sessions: Vec<SessionResources>,
    pub host_memory_available_kib: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionStatus {
    pub session: SessionId,
    pub lifecycle: Lifecycle,
    pub control: ControlView,
    pub browser_alive: bool,
    pub restarts: u32,
    /// False while the runtime cannot record the session's state. Until it
    /// can, actions, and control changes that grant authority, are refused
    /// with `state_not_durable`.
    #[serde(default = "recorded")]
    pub state_durable: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RuntimeVersion {
    pub runtime: String,
    pub api: ApiVersion,
    pub engine: EngineInfo,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn requests_refuse_unknown_fields() {
        let ok = json!({"epoch": 3, "url": "https://example.test/"});
        assert!(serde_json::from_value::<Navigate>(ok).is_ok());
        let extra = json!({"epoch": 3, "url": "https://example.test/", "tenant": "ten_x"});
        assert!(serde_json::from_value::<Navigate>(extra).is_err());
        let no_epoch = json!({"url": "https://example.test/"});
        assert!(serde_json::from_value::<Navigate>(no_epoch).is_err());
    }

    #[test]
    fn control_bodies_have_the_documented_shape() {
        let take: RequestControl =
            serde_json::from_value(json!({"action": "take", "private": true})).unwrap();
        assert_eq!(take, RequestControl::Take { private: true });
        let accept: TransferControl =
            serde_json::from_value(json!({"action": "accept", "epoch": 9})).unwrap();
        assert_eq!(accept, TransferControl::Accept { epoch: Epoch(9) });
        assert!(serde_json::from_value::<TransferControl>(json!({"action": "accept"})).is_err());
    }

    #[test]
    fn sensitive_values_have_no_content_field() {
        let v = serde_json::to_value(FieldValue::Redacted { length: 8 }).unwrap();
        assert_eq!(v, json!({"kind": "redacted", "value": {"length": 8}}));
    }

    #[test]
    fn viewports_are_bounded() {
        assert!(Viewport::default().validate().is_ok());
        assert!(Viewport {
            width: 100_000,
            height: 800,
            scale: 1.0
        }
        .validate()
        .is_err());
        assert!(Viewport {
            width: 1280,
            height: 800,
            scale: 0.0
        }
        .validate()
        .is_err());
    }
}
