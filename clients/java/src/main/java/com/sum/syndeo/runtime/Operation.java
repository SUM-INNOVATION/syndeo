// Generated from crates/syndeo-runtime-core/src/ops.rs and error.rs. Do not
// edit: `SYNDEO_BLESS=1 cargo test -p syndeo-runtime-core` rewrites it, and a
// test fails when it and the tables differ.

package com.sum.syndeo.runtime;

/**
 * Every operation of API v1: its method, path template, idempotency rule,
 * deadlines, and what a client may do if no answer arrives.
 */
public enum Operation {
    /** API versions, operations, and this runtime's engine capabilities. */
    CAPABILITIES("capabilities", "GET", "/v1/capabilities", Keyed.NO, IfNoAnswer.SAFE, 2000, 60000),
    /** Create a session (ephemeral or persistent profile) owned by the caller's tenant. */
    CREATE_SESSION("create_session", "POST", "/v1/sessions", Keyed.REQUIRED, IfNoAnswer.SAME_KEY, 30000, 60000),
    /** A session's configuration, lifecycle state and control state. */
    GET_SESSION("get_session", "GET", "/v1/sessions/{session}", Keyed.NO, IfNoAnswer.SAFE, 2000, 60000),
    /** The caller tenant's sessions. */
    LIST_SESSIONS("list_sessions", "GET", "/v1/sessions", Keyed.NO, IfNoAnswer.SAFE, 5000, 60000),
    /** Start the session's browser; control starts paused. */
    OPEN_SESSION("open_session", "POST", "/v1/sessions/{session}/open", Keyed.OPTIONAL, IfNoAnswer.CHECK_STATE, 30000, 60000),
    /** Freeze the browser (memory kept) or hibernate it (profile kept, process stopped). */
    SUSPEND_SESSION("suspend_session", "POST", "/v1/sessions/{session}/suspend", Keyed.OPTIONAL, IfNoAnswer.CHECK_STATE, 30000, 60000),
    /** Thaw or reopen a suspended session; control comes back paused. */
    RESUME_SESSION("resume_session", "POST", "/v1/sessions/{session}/resume", Keyed.OPTIONAL, IfNoAnswer.CHECK_STATE, 30000, 60000),
    /** Reopen a persistent session's profile and recorded tabs after a crash or restart; control comes back paused with no holder. */
    RESTORE_SESSION("restore_session", "POST", "/v1/sessions/{session}/restore", Keyed.OPTIONAL, IfNoAnswer.CHECK_STATE, 60000, 60000),
    /** Stop the browser; an ephemeral profile is deleted, a persistent one kept. */
    CLOSE_SESSION("close_session", "POST", "/v1/sessions/{session}/close", Keyed.OPTIONAL, IfNoAnswer.CHECK_STATE, 30000, 60000),
    /** Stop the browser and delete the profile, downloads, buffers and records per the retention policy. */
    DELETE_SESSION("delete_session", "DELETE", "/v1/sessions/{session}", Keyed.OPTIONAL, IfNoAnswer.CHECK_STATE, 60000, 60000),
    /** Mark the task done; no further input is accepted. */
    COMPLETE_SESSION("complete_session", "POST", "/v1/sessions/{session}/complete", Keyed.OPTIONAL, IfNoAnswer.CHECK_STATE, 5000, 60000),
    /** Load an address in the active tab (http/https only, subject to the network policy). */
    NAVIGATE("navigate", "POST", "/v1/sessions/{session}/navigate", Keyed.REQUIRED, IfNoAnswer.SAME_KEY, 30000, 60000),
    /** History back in the active tab. */
    GO_BACK("go_back", "POST", "/v1/sessions/{session}/back", Keyed.REQUIRED, IfNoAnswer.SAME_KEY, 30000, 60000),
    /** History forward in the active tab. */
    GO_FORWARD("go_forward", "POST", "/v1/sessions/{session}/forward", Keyed.REQUIRED, IfNoAnswer.SAME_KEY, 30000, 60000),
    /** Reload the active tab (may resubmit; consequential). */
    RELOAD("reload", "POST", "/v1/sessions/{session}/reload", Keyed.REQUIRED, IfNoAnswer.SAME_KEY, 30000, 60000),
    /** The session's tabs: ids, titles, origins, which is active. */
    LIST_TABS("list_tabs", "GET", "/v1/sessions/{session}/tabs", Keyed.NO, IfNoAnswer.SAFE, 5000, 60000),
    /** Open a tab, optionally at an address. */
    CREATE_TAB("create_tab", "POST", "/v1/sessions/{session}/tabs", Keyed.REQUIRED, IfNoAnswer.SAME_KEY, 30000, 60000),
    /** Make a tab the active one. */
    SWITCH_TAB("switch_tab", "POST", "/v1/sessions/{session}/tabs/{tab}/activate", Keyed.OPTIONAL, IfNoAnswer.SAME_KEY, 5000, 60000),
    /** Close a tab. */
    CLOSE_TAB("close_tab", "DELETE", "/v1/sessions/{session}/tabs/{tab}", Keyed.REQUIRED, IfNoAnswer.SAME_KEY, 10000, 60000),
    /** The active tab's origin and document revision. */
    GET_CURRENT_ORIGIN("get_current_origin", "GET", "/v1/sessions/{session}/origin", Keyed.NO, IfNoAnswer.SAFE, 2000, 60000),
    /** A combined observation: state, interactive elements with references, visible text. */
    OBSERVE_PAGE("observe_page", "POST", "/v1/sessions/{session}/observe", Keyed.NO, IfNoAnswer.SAFE, 10000, 60000),
    /** The accessibility tree of the active tab. */
    GET_ACCESSIBILITY_TREE("get_accessibility_tree", "GET", "/v1/sessions/{session}/accessibility", Keyed.NO, IfNoAnswer.SAFE, 10000, 60000),
    /** Headings, landmarks, forms and links, with element references. */
    GET_DOCUMENT_STRUCTURE("get_document_structure", "GET", "/v1/sessions/{session}/document", Keyed.NO, IfNoAnswer.SAFE, 10000, 60000),
    /** Find elements by role, label, text or CSS selector; returns references. */
    INSPECT_ELEMENTS("inspect_elements", "POST", "/v1/sessions/{session}/elements/inspect", Keyed.NO, IfNoAnswer.SAFE, 10000, 60000),
    /** Form fields with labels, types and current values (sensitive values redacted). */
    INSPECT_FIELDS("inspect_fields", "GET", "/v1/sessions/{session}/fields", Keyed.NO, IfNoAnswer.SAFE, 10000, 60000),
    /** The rendered text of the active tab. */
    GET_VISIBLE_TEXT("get_visible_text", "GET", "/v1/sessions/{session}/text", Keyed.NO, IfNoAnswer.SAFE, 10000, 60000),
    /** One image of the active tab's viewport. */
    CAPTURE_VIEW("capture_view", "POST", "/v1/sessions/{session}/capture", Keyed.NO, IfNoAnswer.SAFE, 10000, 60000),
    /** Origin, address, title, document revision, load state, focused element, control epoch — what an agent verifies before resuming. */
    GET_PAGE_STATE("get_page_state", "GET", "/v1/sessions/{session}/state", Keyed.NO, IfNoAnswer.SAFE, 5000, 60000),
    /** Click an element by reference. */
    CLICK("click", "POST", "/v1/sessions/{session}/click", Keyed.REQUIRED, IfNoAnswer.SAME_KEY, 10000, 60000),
    /** Focus an element by reference. */
    FOCUS("focus", "POST", "/v1/sessions/{session}/focus", Keyed.OPTIONAL, IfNoAnswer.SAME_KEY, 5000, 60000),
    /** Type text into an element; audited by length, never content. */
    TYPE("type", "POST", "/v1/sessions/{session}/type", Keyed.REQUIRED, IfNoAnswer.SAME_KEY, 30000, 60000),
    /** Choose an option of a select element by value or label. */
    SELECT("select", "POST", "/v1/sessions/{session}/select", Keyed.REQUIRED, IfNoAnswer.SAME_KEY, 10000, 60000),
    /** Scroll the page or an element. */
    SCROLL("scroll", "POST", "/v1/sessions/{session}/scroll", Keyed.OPTIONAL, IfNoAnswer.SAME_KEY, 10000, 60000),
    /** Make a checkbox or radio checked (no-op if already). */
    CHECK("check", "POST", "/v1/sessions/{session}/check", Keyed.REQUIRED, IfNoAnswer.SAME_KEY, 10000, 60000),
    /** Make a checkbox unchecked (no-op if already). */
    UNCHECK("uncheck", "POST", "/v1/sessions/{session}/uncheck", Keyed.REQUIRED, IfNoAnswer.SAME_KEY, 10000, 60000),
    /** Attach a file the caller supplies to a file input; never a host path. */
    UPLOAD_FILE("upload_file", "POST", "/v1/sessions/{session}/upload", Keyed.REQUIRED, IfNoAnswer.SAME_KEY, 60000, 60000),
    /** The control's live value / checked / selected state from the engine, not the attribute. */
    READ_FIELD("read_field", "POST", "/v1/sessions/{session}/fields/read", Keyed.NO, IfNoAnswer.SAFE, 5000, 60000),
    /** Compare a field's live value with an expected value; the answer is match or mismatch. */
    VERIFY_FIELD("verify_field", "POST", "/v1/sessions/{session}/fields/verify", Keyed.NO, IfNoAnswer.SAFE, 5000, 60000),
    /** Wait for load, an element, text, or an origin, up to a deadline. */
    WAIT_FOR_CONDITION("wait_for_condition", "POST", "/v1/sessions/{session}/wait", Keyed.NO, IfNoAnswer.SAFE, 30000, 60000),
    /** Subscribe to the live view; returns a stream id and a one-time socket ticket. */
    START_STREAM("start_stream", "POST", "/v1/sessions/{session}/streams", Keyed.NO, IfNoAnswer.SAFE, 10000, 60000),
    /** End a subscription. */
    STOP_STREAM("stop_stream", "DELETE", "/v1/sessions/{session}/streams/{stream}", Keyed.NO, IfNoAnswer.SAFE, 5000, 60000),
    /** The subscription's server-sent events: frames, control changes, revocation; closed at once for agents and applications when private mode begins. */
    STREAM_EVENTS("stream_events", "GET", "/v1/sessions/{session}/streams/{stream}/events", Keyed.NO, IfNoAnswer.SAFE, 3600000, 3600000),
    /** A person takes control (optionally private), or acknowledges a request; an agent asks for a person. */
    REQUEST_CONTROL("request_control", "POST", "/v1/sessions/{session}/control/request", Keyed.NO, IfNoAnswer.CHECK_STATE, 5000, 60000),
    /** Application assigns a fresh session to an agent; a person offers or withdraws; an agent accepts at a verified epoch. */
    TRANSFER_CONTROL("transfer_control", "POST", "/v1/sessions/{session}/control/transfer", Keyed.NO, IfNoAnswer.CHECK_STATE, 5000, 60000),
    /** The holder gives control up; nobody holds it afterwards. */
    RELEASE_CONTROL("release_control", "POST", "/v1/sessions/{session}/control/release", Keyed.NO, IfNoAnswer.CHECK_STATE, 5000, 60000),
    /** Stop agent work; never takes control from a person. */
    PAUSE_EXECUTION("pause_execution", "POST", "/v1/sessions/{session}/control/pause", Keyed.NO, IfNoAnswer.CHECK_STATE, 5000, 60000),
    /** Give a paused session back to its agent — only if no person was involved since; otherwise a person must offer. */
    RESUME_EXECUTION("resume_execution", "POST", "/v1/sessions/{session}/control/resume", Keyed.NO, IfNoAnswer.CHECK_STATE, 5000, 60000),
    /** The controlling person hides the session from agents and applications; acknowledged only after revocation completes. */
    ENTER_PRIVATE_MODE("enter_private_mode", "POST", "/v1/sessions/{session}/control/private", Keyed.NO, IfNoAnswer.CHECK_STATE, 5000, 60000),
    /** Leave private mode; agent observation stays revoked. */
    EXIT_PRIVATE_MODE("exit_private_mode", "DELETE", "/v1/sessions/{session}/control/private", Keyed.NO, IfNoAnswer.CHECK_STATE, 5000, 60000),
    /** The controlling person lets agents observe again. */
    ALLOW_AGENT_OBSERVATION("allow_agent_observation", "POST", "/v1/sessions/{session}/control/observation", Keyed.NO, IfNoAnswer.CHECK_STATE, 5000, 60000),
    /** Raw pointer events in stream coordinates, with the frame's viewport revision. */
    SEND_POINTER_INPUT("send_pointer_input", "POST", "/v1/sessions/{session}/input/pointer", Keyed.OPTIONAL, IfNoAnswer.SAME_KEY, 2000, 60000),
    /** Raw key events and IME composition; never logged. */
    SEND_KEYBOARD_INPUT("send_keyboard_input", "POST", "/v1/sessions/{session}/input/keyboard", Keyed.OPTIONAL, IfNoAnswer.SAME_KEY, 2000, 60000),
    /** Raw touch events in stream coordinates. */
    SEND_TOUCH_INPUT("send_touch_input", "POST", "/v1/sessions/{session}/input/touch", Keyed.OPTIONAL, IfNoAnswer.SAME_KEY, 2000, 60000),
    /** Liveness and readiness, with no tenant data; the only unauthenticated operation. */
    GET_HEALTH("get_health", "GET", "/v1/health", Keyed.NO, IfNoAnswer.SAFE, 1000, 60000),
    /** Per-session memory, CPU, processes and storage for the caller's tenant; host totals for operators. */
    GET_RESOURCE_USAGE("get_resource_usage", "GET", "/v1/runtime/resources", Keyed.NO, IfNoAnswer.SAFE, 5000, 60000),
    /** Lifecycle state, health of the browser process, control phase and epoch. */
    GET_SESSION_STATUS("get_session_status", "GET", "/v1/sessions/{session}/status", Keyed.NO, IfNoAnswer.SAFE, 2000, 60000),
    /** Runtime, API and engine versions. */
    GET_RUNTIME_VERSION("get_runtime_version", "GET", "/v1/runtime/version", Keyed.NO, IfNoAnswer.SAFE, 1000, 60000),
    /** The engine capabilities this deployment offers. */
    GET_SUPPORTED_CAPABILITIES("get_supported_capabilities", "GET", "/v1/runtime/capabilities", Keyed.NO, IfNoAnswer.SAFE, 1000, 60000),
    /** Mint a short-lived token for an agent or a person, scoped to the application's tenant, chosen sessions and a subset of its scopes. */
    ISSUE_ACTOR_TOKEN("issue_actor_token", "POST", "/v1/actors/tokens", Keyed.NO, IfNoAnswer.SAFE, 5000, 60000),
    /** Revoke every token of an actor at once; requests in flight with them are refused at their next fence. */
    REVOKE_ACTOR("revoke_actor", "DELETE", "/v1/actors/{actor}/tokens", Keyed.NO, IfNoAnswer.CHECK_STATE, 5000, 60000);

    private final String wireName;
    private final String method;
    private final String path;
    private final Keyed keyed;
    private final IfNoAnswer ifNoAnswer;
    private final int timeoutMs;
    private final int maxTimeoutMs;

    Operation(
            String wireName,
            String method,
            String path,
            Keyed keyed,
            IfNoAnswer ifNoAnswer,
            int timeoutMs,
            int maxTimeoutMs) {
        this.wireName = wireName;
        this.method = method;
        this.path = path;
        this.keyed = keyed;
        this.ifNoAnswer = ifNoAnswer;
        this.timeoutMs = timeoutMs;
        this.maxTimeoutMs = maxTimeoutMs;
    }

    /** Its name in API v1, for example {@code create_session}. */
    public String wireName() {
        return wireName;
    }

    /** The HTTP method. */
    public String method() {
        return method;
    }

    /** The path template; {@code {session}}, {@code {tab}}, {@code {stream}} and {@code {actor}} are identifiers. */
    public String path() {
        return path;
    }

    /** Whether it takes an {@code Idempotency-Key}. */
    public Keyed keyed() {
        return keyed;
    }

    /** What a client may do if it gets no answer at all. */
    public IfNoAnswer ifNoAnswer() {
        return ifNoAnswer;
    }

    /** The runtime's deadline when the request names none, in milliseconds. */
    public int timeoutMs() {
        return timeoutMs;
    }

    /** The longest deadline a request may ask for, in milliseconds. */
    public int maxTimeoutMs() {
        return maxTimeoutMs;
    }
}
