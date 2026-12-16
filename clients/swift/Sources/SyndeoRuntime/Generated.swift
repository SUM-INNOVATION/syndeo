// Generated from crates/syndeo-runtime-core/src/ops.rs and error.rs. Do not
// edit: `SYNDEO_BLESS=1 cargo test -p syndeo-runtime-core` rewrites it, and a
// test fails when it and the tables differ.

/// Every operation of API v1.
public enum Operation: String, CaseIterable, Sendable {
    /// API versions, operations, and this runtime's engine capabilities
    case capabilities = "capabilities"
    /// Create a session (ephemeral or persistent profile) owned by the caller's tenant
    case createSession = "create_session"
    /// A session's configuration, lifecycle state and control state
    case getSession = "get_session"
    /// The caller tenant's sessions
    case listSessions = "list_sessions"
    /// Start the session's browser; control starts paused
    case openSession = "open_session"
    /// Freeze the browser (memory kept) or hibernate it (profile kept, process stopped)
    case suspendSession = "suspend_session"
    /// Thaw or reopen a suspended session; control comes back paused
    case resumeSession = "resume_session"
    /// Reopen a persistent session's profile and recorded tabs after a crash or restart; control comes back paused with no holder
    case restoreSession = "restore_session"
    /// Stop the browser; an ephemeral profile is deleted, a persistent one kept
    case closeSession = "close_session"
    /// Stop the browser and delete the profile, downloads, buffers and records per the retention policy
    case deleteSession = "delete_session"
    /// Mark the task done; no further input is accepted
    case completeSession = "complete_session"
    /// Load an address in the active tab (http/https only, subject to the network policy)
    case navigate = "navigate"
    /// History back in the active tab
    case goBack = "go_back"
    /// History forward in the active tab
    case goForward = "go_forward"
    /// Reload the active tab (may resubmit; consequential)
    case reload = "reload"
    /// The session's tabs: ids, titles, origins, which is active
    case listTabs = "list_tabs"
    /// Open a tab, optionally at an address
    case createTab = "create_tab"
    /// Make a tab the active one
    case switchTab = "switch_tab"
    /// Close a tab
    case closeTab = "close_tab"
    /// The active tab's origin and document revision
    case getCurrentOrigin = "get_current_origin"
    /// A combined observation: state, interactive elements with references, visible text
    case observePage = "observe_page"
    /// The accessibility tree of the active tab
    case getAccessibilityTree = "get_accessibility_tree"
    /// Headings, landmarks, forms and links, with element references
    case getDocumentStructure = "get_document_structure"
    /// Find elements by role, label, text or CSS selector; returns references
    case inspectElements = "inspect_elements"
    /// Form fields with labels, types and current values (sensitive values redacted)
    case inspectFields = "inspect_fields"
    /// The rendered text of the active tab
    case getVisibleText = "get_visible_text"
    /// One image of the active tab's viewport
    case captureView = "capture_view"
    /// Origin, address, title, document revision, load state, focused element, control epoch — what an agent verifies before resuming
    case getPageState = "get_page_state"
    /// Click an element by reference
    case click = "click"
    /// Focus an element by reference
    case focus = "focus"
    /// Type text into an element; audited by length, never content
    case type = "type"
    /// Choose an option of a select element by value or label
    case select = "select"
    /// Scroll the page or an element
    case scroll = "scroll"
    /// Make a checkbox or radio checked (no-op if already)
    case check = "check"
    /// Make a checkbox unchecked (no-op if already)
    case uncheck = "uncheck"
    /// Attach a file the caller supplies to a file input; never a host path
    case uploadFile = "upload_file"
    /// The control's live value / checked / selected state from the engine, not the attribute
    case readField = "read_field"
    /// Compare a field's live value with an expected value; the answer is match or mismatch
    case verifyField = "verify_field"
    /// Wait for load, an element, text, or an origin, up to a deadline
    case waitForCondition = "wait_for_condition"
    /// Subscribe to the live view; returns a stream id and a one-time socket ticket
    case startStream = "start_stream"
    /// End a subscription
    case stopStream = "stop_stream"
    /// The subscription's server-sent events: frames, control changes, revocation; closed at once for agents and applications when private mode begins
    case streamEvents = "stream_events"
    /// A person takes control (optionally private), or acknowledges a request; an agent asks for a person
    case requestControl = "request_control"
    /// Application assigns a fresh session to an agent; a person offers or withdraws; an agent accepts at a verified epoch
    case transferControl = "transfer_control"
    /// The holder gives control up; nobody holds it afterwards
    case releaseControl = "release_control"
    /// Stop agent work; never takes control from a person
    case pauseExecution = "pause_execution"
    /// Give a paused session back to its agent — only if no person was involved since; otherwise a person must offer
    case resumeExecution = "resume_execution"
    /// The controlling person hides the session from agents and applications; acknowledged only after revocation completes
    case enterPrivateMode = "enter_private_mode"
    /// Leave private mode; agent observation stays revoked
    case exitPrivateMode = "exit_private_mode"
    /// The controlling person lets agents observe again
    case allowAgentObservation = "allow_agent_observation"
    /// Raw pointer events in stream coordinates, with the frame's viewport revision
    case sendPointerInput = "send_pointer_input"
    /// Raw key events and IME composition; never logged
    case sendKeyboardInput = "send_keyboard_input"
    /// Raw touch events in stream coordinates
    case sendTouchInput = "send_touch_input"
    /// Liveness and readiness, with no tenant data; the only unauthenticated operation
    case getHealth = "get_health"
    /// Per-session memory, CPU, processes and storage for the caller's tenant; host totals for operators
    case getResourceUsage = "get_resource_usage"
    /// Lifecycle state, health of the browser process, control phase and epoch
    case getSessionStatus = "get_session_status"
    /// Runtime, API and engine versions
    case getRuntimeVersion = "get_runtime_version"
    /// The engine capabilities this deployment offers
    case getSupportedCapabilities = "get_supported_capabilities"
    /// Mint a short-lived token for an agent or a person, scoped to the application's tenant, chosen sessions and a subset of its scopes
    case issueActorToken = "issue_actor_token"
    /// Revoke every token of an actor at once; requests in flight with them are refused at their next fence
    case revokeActor = "revoke_actor"
}

extension Operation {
    /// Its method, path template, idempotency rule and deadlines.
    public var spec: OperationSpec {
        switch self {
        case .capabilities:
            OperationSpec(method: "GET", path: "/v1/capabilities", keyed: .no, timeoutMs: 2000, maxTimeoutMs: 60000)
        case .createSession:
            OperationSpec(method: "POST", path: "/v1/sessions", keyed: .required, timeoutMs: 30000, maxTimeoutMs: 60000)
        case .getSession:
            OperationSpec(method: "GET", path: "/v1/sessions/{session}", keyed: .no, timeoutMs: 2000, maxTimeoutMs: 60000)
        case .listSessions:
            OperationSpec(method: "GET", path: "/v1/sessions", keyed: .no, timeoutMs: 5000, maxTimeoutMs: 60000)
        case .openSession:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/open", keyed: .optional, timeoutMs: 30000, maxTimeoutMs: 60000)
        case .suspendSession:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/suspend", keyed: .optional, timeoutMs: 30000, maxTimeoutMs: 60000)
        case .resumeSession:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/resume", keyed: .optional, timeoutMs: 30000, maxTimeoutMs: 60000)
        case .restoreSession:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/restore", keyed: .optional, timeoutMs: 60000, maxTimeoutMs: 60000)
        case .closeSession:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/close", keyed: .optional, timeoutMs: 30000, maxTimeoutMs: 60000)
        case .deleteSession:
            OperationSpec(method: "DELETE", path: "/v1/sessions/{session}", keyed: .optional, timeoutMs: 60000, maxTimeoutMs: 60000)
        case .completeSession:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/complete", keyed: .optional, timeoutMs: 5000, maxTimeoutMs: 60000)
        case .navigate:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/navigate", keyed: .required, timeoutMs: 30000, maxTimeoutMs: 60000)
        case .goBack:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/back", keyed: .required, timeoutMs: 30000, maxTimeoutMs: 60000)
        case .goForward:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/forward", keyed: .required, timeoutMs: 30000, maxTimeoutMs: 60000)
        case .reload:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/reload", keyed: .required, timeoutMs: 30000, maxTimeoutMs: 60000)
        case .listTabs:
            OperationSpec(method: "GET", path: "/v1/sessions/{session}/tabs", keyed: .no, timeoutMs: 5000, maxTimeoutMs: 60000)
        case .createTab:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/tabs", keyed: .required, timeoutMs: 30000, maxTimeoutMs: 60000)
        case .switchTab:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/tabs/{tab}/activate", keyed: .optional, timeoutMs: 5000, maxTimeoutMs: 60000)
        case .closeTab:
            OperationSpec(method: "DELETE", path: "/v1/sessions/{session}/tabs/{tab}", keyed: .required, timeoutMs: 10000, maxTimeoutMs: 60000)
        case .getCurrentOrigin:
            OperationSpec(method: "GET", path: "/v1/sessions/{session}/origin", keyed: .no, timeoutMs: 2000, maxTimeoutMs: 60000)
        case .observePage:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/observe", keyed: .no, timeoutMs: 10000, maxTimeoutMs: 60000)
        case .getAccessibilityTree:
            OperationSpec(method: "GET", path: "/v1/sessions/{session}/accessibility", keyed: .no, timeoutMs: 10000, maxTimeoutMs: 60000)
        case .getDocumentStructure:
            OperationSpec(method: "GET", path: "/v1/sessions/{session}/document", keyed: .no, timeoutMs: 10000, maxTimeoutMs: 60000)
        case .inspectElements:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/elements/inspect", keyed: .no, timeoutMs: 10000, maxTimeoutMs: 60000)
        case .inspectFields:
            OperationSpec(method: "GET", path: "/v1/sessions/{session}/fields", keyed: .no, timeoutMs: 10000, maxTimeoutMs: 60000)
        case .getVisibleText:
            OperationSpec(method: "GET", path: "/v1/sessions/{session}/text", keyed: .no, timeoutMs: 10000, maxTimeoutMs: 60000)
        case .captureView:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/capture", keyed: .no, timeoutMs: 10000, maxTimeoutMs: 60000)
        case .getPageState:
            OperationSpec(method: "GET", path: "/v1/sessions/{session}/state", keyed: .no, timeoutMs: 5000, maxTimeoutMs: 60000)
        case .click:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/click", keyed: .required, timeoutMs: 10000, maxTimeoutMs: 60000)
        case .focus:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/focus", keyed: .optional, timeoutMs: 5000, maxTimeoutMs: 60000)
        case .type:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/type", keyed: .required, timeoutMs: 30000, maxTimeoutMs: 60000)
        case .select:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/select", keyed: .required, timeoutMs: 10000, maxTimeoutMs: 60000)
        case .scroll:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/scroll", keyed: .optional, timeoutMs: 10000, maxTimeoutMs: 60000)
        case .check:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/check", keyed: .required, timeoutMs: 10000, maxTimeoutMs: 60000)
        case .uncheck:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/uncheck", keyed: .required, timeoutMs: 10000, maxTimeoutMs: 60000)
        case .uploadFile:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/upload", keyed: .required, timeoutMs: 60000, maxTimeoutMs: 60000)
        case .readField:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/fields/read", keyed: .no, timeoutMs: 5000, maxTimeoutMs: 60000)
        case .verifyField:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/fields/verify", keyed: .no, timeoutMs: 5000, maxTimeoutMs: 60000)
        case .waitForCondition:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/wait", keyed: .no, timeoutMs: 30000, maxTimeoutMs: 60000)
        case .startStream:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/streams", keyed: .no, timeoutMs: 10000, maxTimeoutMs: 60000)
        case .stopStream:
            OperationSpec(method: "DELETE", path: "/v1/sessions/{session}/streams/{stream}", keyed: .no, timeoutMs: 5000, maxTimeoutMs: 60000)
        case .streamEvents:
            OperationSpec(method: "GET", path: "/v1/sessions/{session}/streams/{stream}/events", keyed: .no, timeoutMs: 3600000, maxTimeoutMs: 3600000)
        case .requestControl:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/control/request", keyed: .no, timeoutMs: 5000, maxTimeoutMs: 60000)
        case .transferControl:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/control/transfer", keyed: .no, timeoutMs: 5000, maxTimeoutMs: 60000)
        case .releaseControl:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/control/release", keyed: .no, timeoutMs: 5000, maxTimeoutMs: 60000)
        case .pauseExecution:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/control/pause", keyed: .no, timeoutMs: 5000, maxTimeoutMs: 60000)
        case .resumeExecution:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/control/resume", keyed: .no, timeoutMs: 5000, maxTimeoutMs: 60000)
        case .enterPrivateMode:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/control/private", keyed: .no, timeoutMs: 5000, maxTimeoutMs: 60000)
        case .exitPrivateMode:
            OperationSpec(method: "DELETE", path: "/v1/sessions/{session}/control/private", keyed: .no, timeoutMs: 5000, maxTimeoutMs: 60000)
        case .allowAgentObservation:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/control/observation", keyed: .no, timeoutMs: 5000, maxTimeoutMs: 60000)
        case .sendPointerInput:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/input/pointer", keyed: .optional, timeoutMs: 2000, maxTimeoutMs: 60000)
        case .sendKeyboardInput:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/input/keyboard", keyed: .optional, timeoutMs: 2000, maxTimeoutMs: 60000)
        case .sendTouchInput:
            OperationSpec(method: "POST", path: "/v1/sessions/{session}/input/touch", keyed: .optional, timeoutMs: 2000, maxTimeoutMs: 60000)
        case .getHealth:
            OperationSpec(method: "GET", path: "/v1/health", keyed: .no, timeoutMs: 1000, maxTimeoutMs: 60000)
        case .getResourceUsage:
            OperationSpec(method: "GET", path: "/v1/runtime/resources", keyed: .no, timeoutMs: 5000, maxTimeoutMs: 60000)
        case .getSessionStatus:
            OperationSpec(method: "GET", path: "/v1/sessions/{session}/status", keyed: .no, timeoutMs: 2000, maxTimeoutMs: 60000)
        case .getRuntimeVersion:
            OperationSpec(method: "GET", path: "/v1/runtime/version", keyed: .no, timeoutMs: 1000, maxTimeoutMs: 60000)
        case .getSupportedCapabilities:
            OperationSpec(method: "GET", path: "/v1/runtime/capabilities", keyed: .no, timeoutMs: 1000, maxTimeoutMs: 60000)
        case .issueActorToken:
            OperationSpec(method: "POST", path: "/v1/actors/tokens", keyed: .no, timeoutMs: 5000, maxTimeoutMs: 60000)
        case .revokeActor:
            OperationSpec(method: "DELETE", path: "/v1/actors/{actor}/tokens", keyed: .no, timeoutMs: 5000, maxTimeoutMs: 60000)
        }
    }
}

extension ErrorCode {
    public static let invalidRequest = ErrorCode(rawValue: "invalid_request")
    public static let unauthenticated = ErrorCode(rawValue: "unauthenticated")
    public static let forbidden = ErrorCode(rawValue: "forbidden")
    public static let notFound = ErrorCode(rawValue: "not_found")
    public static let controlConflict = ErrorCode(rawValue: "control_conflict")
    public static let staleEpoch = ErrorCode(rawValue: "stale_epoch")
    public static let notController = ErrorCode(rawValue: "not_controller")
    public static let observationRevoked = ErrorCode(rawValue: "observation_revoked")
    public static let staleElementReference = ErrorCode(rawValue: "stale_element_reference")
    public static let staleViewport = ErrorCode(rawValue: "stale_viewport")
    public static let elementNotFound = ErrorCode(rawValue: "element_not_found")
    public static let idempotencyKeyRequired = ErrorCode(rawValue: "idempotency_key_required")
    public static let idempotencyKeyReused = ErrorCode(rawValue: "idempotency_key_reused")
    public static let operationInProgress = ErrorCode(rawValue: "operation_in_progress")
    public static let outcomeUnknown = ErrorCode(rawValue: "outcome_unknown")
    public static let unsupportedCapability = ErrorCode(rawValue: "unsupported_capability")
    public static let timeout = ErrorCode(rawValue: "timeout")
    public static let cancelled = ErrorCode(rawValue: "cancelled")
    public static let resourceExhausted = ErrorCode(rawValue: "resource_exhausted")
    public static let rateLimited = ErrorCode(rawValue: "rate_limited")
    public static let sessionUnavailable = ErrorCode(rawValue: "session_unavailable")
    public static let stateNotDurable = ErrorCode(rawValue: "state_not_durable")
    public static let requestTimeout = ErrorCode(rawValue: "request_timeout")
    public static let destinationRefused = ErrorCode(rawValue: "destination_refused")
    public static let actionFailed = ErrorCode(rawValue: "action_failed")
    public static let `internal` = ErrorCode(rawValue: "internal")

    /// Every code API v1 defines.
    public static let all: [ErrorCode] = [
        .invalidRequest,
        .unauthenticated,
        .forbidden,
        .notFound,
        .controlConflict,
        .staleEpoch,
        .notController,
        .observationRevoked,
        .staleElementReference,
        .staleViewport,
        .elementNotFound,
        .idempotencyKeyRequired,
        .idempotencyKeyReused,
        .operationInProgress,
        .outcomeUnknown,
        .unsupportedCapability,
        .timeout,
        .cancelled,
        .resourceExhausted,
        .rateLimited,
        .sessionUnavailable,
        .stateNotDurable,
        .requestTimeout,
        .destinationRefused,
        .actionFailed,
        .`internal`,
    ]
}
