package com.sum.syndeo.runtime;

import static com.sum.syndeo.runtime.Json.asStr;
import static com.sum.syndeo.runtime.Json.bool;
import static com.sum.syndeo.runtime.Json.field;
import static com.sum.syndeo.runtime.Json.list;
import static com.sum.syndeo.runtime.Json.num;
import static com.sum.syndeo.runtime.Json.obj;
import static com.sum.syndeo.runtime.Json.optBool;
import static com.sum.syndeo.runtime.Json.optObj;
import static com.sum.syndeo.runtime.Json.optStr;
import static com.sum.syndeo.runtime.Json.optStrings;
import static com.sum.syndeo.runtime.Json.optU32;
import static com.sum.syndeo.runtime.Json.str;
import static com.sum.syndeo.runtime.Json.stringArray;
import static com.sum.syndeo.runtime.Json.strings;
import static com.sum.syndeo.runtime.Json.u32;
import static com.sum.syndeo.runtime.Json.u64;

import java.util.Base64;
import java.util.List;
import java.util.Objects;
import java.util.Optional;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.node.ArrayNode;
import tools.jackson.databind.node.ObjectNode;

/**
 * Request and response bodies of API v1, as {@code syndeo-runtime-core}'s {@code model.rs}
 * defines them. Requests refuse unknown fields, so these send only what the server knows, and
 * leave out optional fields that are null.
 *
 * <p>Identifiers (sessions, actors, tabs, streams, element references) are strings; epochs,
 * revisions and sequence numbers are {@code long}s.
 */
public final class Model {
    private Model() {}

    // ------------------------------------------------------------------ open enumerations

    /**
     * A control phase. Phases this client does not know still decode.
     *
     * @param value the phase as the runtime sends it
     */
    public record Phase(String value) {
        /** @param value the phase as the runtime sends it */
        public Phase {
            Objects.requireNonNull(value, "value");
        }

        public static final Phase PAUSED = new Phase("paused");
        public static final Phase AGENT_CONTROLLED = new Phase("agent_controlled");
        public static final Phase HUMAN_INTERVENTION_REQUESTED = new Phase("human_intervention_requested");
        public static final Phase WAITING_FOR_HUMAN = new Phase("waiting_for_human");
        public static final Phase HUMAN_CONTROLLED = new Phase("human_controlled");
        public static final Phase RESUME_REQUESTED = new Phase("resume_requested");
        public static final Phase DISCONNECTED = new Phase("disconnected");
        public static final Phase COMPLETED = new Phase("completed");
        public static final Phase FAILED = new Phase("failed");
        public static final Phase TERMINATED = new Phase("terminated");

        @Override
        public String toString() {
            return value;
        }
    }

    /**
     * A session's lifecycle, separate from who controls it. Values this client does not know
     * still decode.
     *
     * @param value the lifecycle state as the runtime sends it
     */
    public record Lifecycle(String value) {
        /** @param value the lifecycle state as the runtime sends it */
        public Lifecycle {
            Objects.requireNonNull(value, "value");
        }

        public static final Lifecycle CREATED = new Lifecycle("created");
        public static final Lifecycle STARTING = new Lifecycle("starting");
        public static final Lifecycle RUNNING = new Lifecycle("running");
        public static final Lifecycle FROZEN = new Lifecycle("frozen");
        public static final Lifecycle HIBERNATED = new Lifecycle("hibernated");
        public static final Lifecycle CRASHED = new Lifecycle("crashed");
        public static final Lifecycle CLOSED = new Lifecycle("closed");
        public static final Lifecycle FAILED = new Lifecycle("failed");
        public static final Lifecycle DELETED = new Lifecycle("deleted");

        @Override
        public String toString() {
            return value;
        }
    }

    // ------------------------------------------------------------------ sessions

    /** A session's browser profile. */
    public enum ProfileKind {
        /** Deleted when the session closes. */
        EPHEMERAL("ephemeral"),
        /** Kept until the session is deleted. */
        PERSISTENT("persistent");

        private final String wire;

        ProfileKind(String wire) {
            this.wire = wire;
        }

        /** As the runtime names it. */
        public String wire() {
            return wire;
        }

        static ProfileKind read(JsonNode v) {
            String s = asStr(v, "profile");
            for (ProfileKind k : values()) {
                if (k.wire.equals(s)) {
                    return k;
                }
            }
            throw new Json.Bad("unknown profile kind " + s);
        }
    }

    /**
     * The browser's viewport.
     *
     * @param width CSS pixels
     * @param height CSS pixels
     * @param scale device pixels per CSS pixel, 1.0 to 3.0
     */
    public record Viewport(int width, int height, double scale) {
        ObjectNode json() {
            ObjectNode o = Json.object();
            o.put("width", width);
            o.put("height", height);
            o.put("scale", scale);
            return o;
        }

        static Viewport read(JsonNode n) {
            return new Viewport(u32(n, "width"), u32(n, "height"), num(n, "scale"));
        }
    }

    /**
     * Which destinations a session's browser may reach; enforced in the runtime's egress proxy.
     *
     * @param allowOrigins origins allowed; empty for any the deny list does not name
     * @param denyOrigins origins refused
     * @param downloads whether downloads are allowed
     */
    public record NetworkPolicy(List<String> allowOrigins, List<String> denyOrigins, boolean downloads) {
        /** Lists are copied; null means empty. */
        public NetworkPolicy {
            allowOrigins = allowOrigins == null ? List.of() : List.copyOf(allowOrigins);
            denyOrigins = denyOrigins == null ? List.of() : List.copyOf(denyOrigins);
        }

        /**
         * Only these origins, and no downloads.
         *
         * @param origins the origins allowed
         * @return the policy
         */
        public static NetworkPolicy allowing(String... origins) {
            return new NetworkPolicy(List.of(origins), List.of(), false);
        }

        ObjectNode json() {
            ObjectNode o = Json.object();
            o.set("allow_origins", stringArray(allowOrigins));
            o.set("deny_origins", stringArray(denyOrigins));
            o.put("downloads", downloads);
            return o;
        }

        static NetworkPolicy read(JsonNode n) {
            return new NetworkPolicy(
                    strings(n, "allow_origins"), strings(n, "deny_origins"), bool(n, "downloads"));
        }
    }

    /**
     * The body of {@code create_session}. Null fields are left out, and the runtime's defaults
     * apply.
     *
     * @param profile ephemeral or persistent
     * @param viewport the viewport, or null
     * @param network the network policy, or null
     * @param label for the application's own use; never interpreted
     * @param locale BCP 47, for example {@code en-US}
     * @param idleTimeoutS seconds idle before the session is closed
     * @param open start the browser at once (the runtime's default) rather than on {@code
     *     open_session}
     */
    public record CreateSession(
            ProfileKind profile,
            Viewport viewport,
            NetworkPolicy network,
            String label,
            String locale,
            Integer idleTimeoutS,
            Boolean open) {
        /** The profile is required. */
        public CreateSession {
            Objects.requireNonNull(profile, "profile");
        }

        /**
         * A session with this profile and the runtime's defaults.
         *
         * @param profile ephemeral or persistent
         * @return the body
         */
        public static CreateSession of(ProfileKind profile) {
            return new CreateSession(profile, null, null, null, null, null, null);
        }

        /**
         * @param label the label
         * @return this body with the label
         */
        public CreateSession withLabel(String label) {
            return new CreateSession(profile, viewport, network, label, locale, idleTimeoutS, open);
        }

        /**
         * @param network the network policy
         * @return this body with the policy
         */
        public CreateSession withNetwork(NetworkPolicy network) {
            return new CreateSession(profile, viewport, network, label, locale, idleTimeoutS, open);
        }

        ObjectNode json() {
            ObjectNode o = Json.object();
            o.put("profile", profile.wire());
            if (viewport != null) {
                o.set("viewport", viewport.json());
            }
            if (network != null) {
                o.set("network", network.json());
            }
            if (label != null) {
                o.put("label", label);
            }
            if (locale != null) {
                o.put("locale", locale);
            }
            if (idleTimeoutS != null) {
                o.put("idle_timeout_s", idleTimeoutS.intValue());
            }
            if (open != null) {
                o.put("open", open.booleanValue());
            }
            return o;
        }
    }

    /**
     * The engine behind a session.
     *
     * @param name {@code mock} is the deterministic test provider, never a browser
     * @param version its version
     * @param sandboxed whether the engine's own sandbox is verified active
     */
    public record EngineInfo(String name, String version, boolean sandboxed) {
        static EngineInfo read(JsonNode n) {
            return new EngineInfo(str(n, "name"), str(n, "version"), bool(n, "sandboxed"));
        }
    }

    /**
     * A session's configuration, lifecycle and control state.
     *
     * @param id the session
     * @param profile its profile
     * @param lifecycle its lifecycle state
     * @param control who controls it
     * @param viewport its viewport
     * @param network its network policy
     * @param label the application's label, or null
     * @param createdAt when it was created (RFC 3339)
     * @param engine the engine behind it
     * @param restarts how often its browser was restarted
     */
    public record SessionInfo(
            String id,
            ProfileKind profile,
            Lifecycle lifecycle,
            ControlView control,
            Viewport viewport,
            NetworkPolicy network,
            String label,
            String createdAt,
            EngineInfo engine,
            int restarts) {
        static SessionInfo read(JsonNode n) {
            return new SessionInfo(
                    str(n, "id"),
                    ProfileKind.read(field(n, "profile")),
                    new Lifecycle(str(n, "lifecycle")),
                    ControlView.read(obj(n, "control")),
                    Viewport.read(obj(n, "viewport")),
                    NetworkPolicy.read(obj(n, "network")),
                    optStr(n, "label"),
                    str(n, "created_at"),
                    EngineInfo.read(obj(n, "engine")),
                    u32(n, "restarts"));
        }

        static List<SessionInfo> readList(JsonNode n) {
            return list(n, "sessions", SessionInfo::read);
        }
    }

    /**
     * What {@code delete_session} removed.
     *
     * @param session the session
     * @param profileRemoved whether its profile was removed
     * @param downloadsRemoved whether its downloads were removed
     * @param mediaBuffersDropped whether its media buffers were dropped
     * @param idempotencyRecordsRemoved how many idempotency records were removed
     * @param auditRetainedDays how long its audit records are kept
     */
    public record DeletionReport(
            String session,
            boolean profileRemoved,
            boolean downloadsRemoved,
            boolean mediaBuffersDropped,
            int idempotencyRecordsRemoved,
            int auditRetainedDays) {
        static DeletionReport read(JsonNode n) {
            return new DeletionReport(
                    str(n, "session"),
                    bool(n, "profile_removed"),
                    bool(n, "downloads_removed"),
                    bool(n, "media_buffers_dropped"),
                    u32(n, "idempotency_records_removed"),
                    u32(n, "audit_retained_days"));
        }
    }

    /**
     * A session's status.
     *
     * @param session the session
     * @param lifecycle its lifecycle state
     * @param control who controls it
     * @param browserAlive whether its browser runs
     * @param restarts how often its browser was restarted
     * @param stateDurable false while the runtime cannot record the session's state
     */
    public record SessionStatus(
            String session,
            Lifecycle lifecycle,
            ControlView control,
            boolean browserAlive,
            int restarts,
            boolean stateDurable) {
        static SessionStatus read(JsonNode n) {
            return new SessionStatus(
                    str(n, "session"),
                    new Lifecycle(str(n, "lifecycle")),
                    ControlView.read(obj(n, "control")),
                    bool(n, "browser_alive"),
                    u32(n, "restarts"),
                    optBool(n, "state_durable", true));
        }
    }

    // ------------------------------------------------------------------ control

    /** Who acted: the application, an agent, a person, or the runtime itself. */
    public sealed interface Caller
            permits Caller.Application, Caller.Agent, Caller.Human, Caller.System, Caller.Other {
        /** The application, with its own credential. */
        record Application() implements Caller {}

        /**
         * An agent.
         *
         * @param id the agent's actor id
         */
        record Agent(String id) implements Caller {}

        /**
         * A person.
         *
         * @param id the person's actor id
         */
        record Human(String id) implements Caller {}

        /** The runtime itself. */
        record System() implements Caller {}

        /**
         * A kind this client does not know.
         *
         * @param kind the kind as the runtime sent it
         */
        record Other(String kind) implements Caller {}

    }

    /**
     * Control state as the runtime reports it.
     *
     * @param phase the phase
     * @param epoch rises at every change of who may act
     * @param holder who holds control, or null
     * @param offeredTo the agent control is offered to, or null
     * @param isPrivate a person is acting privately: agents and the application see nothing
     * @param agentObservation whether agents may observe the page
     */
    public record ControlView(
            Phase phase,
            long epoch,
            Caller holder,
            String offeredTo,
            boolean isPrivate,
            boolean agentObservation) {
        static ControlView read(JsonNode n) {
            JsonNode holder = optObj(n, "holder");
            return new ControlView(
                    new Phase(str(n, "phase")),
                    u64(n, "epoch"),
                    holder == null ? null : caller(holder),
                    optStr(n, "offered_to"),
                    bool(n, "private"),
                    bool(n, "agent_observation"));
        }
    }

    /** The body of {@code request_control}. */
    public sealed interface RequestControl
            permits RequestControl.Take, RequestControl.Acknowledge, RequestControl.Intervention {
        /**
         * A person takes control now, privately if asked.
         *
         * @param isPrivate whether agents and the application stop seeing the page
         */
        record Take(boolean isPrivate) implements RequestControl {}

        /** A person has seen an intervention request. */
        record Acknowledge() implements RequestControl {}

        /**
         * An agent or the application asks for a person.
         *
         * @param reason shown to the person, or null
         */
        record Intervention(String reason) implements RequestControl {}

    }

    /** The body of {@code transfer_control}. */
    public sealed interface TransferControl
            permits TransferControl.Assign,
                    TransferControl.Offer,
                    TransferControl.Withdraw,
                    TransferControl.Accept,
                    TransferControl.Reconnect {
        /**
         * The application gives a paused session to an agent.
         *
         * @param agent the agent's actor id
         */
        record Assign(String agent) implements TransferControl {}

        /**
         * A person offers control to an agent.
         *
         * @param agent the agent's actor id
         */
        record Offer(String agent) implements TransferControl {}

        /** A person withdraws an offer. */
        record Withdraw() implements TransferControl {}

        /**
         * The offered agent accepts, at the epoch it verified the page at.
         *
         * @param epoch the epoch
         */
        record Accept(long epoch) implements TransferControl {}

        /** The disconnected holder resumes. */
        record Reconnect() implements TransferControl {}

    }

    /**
     * A control transition.
     *
     * @param from the phase before
     * @param control the control state after
     * @param by who made it
     * @param durable whether the new control state is on disk
     */
    public record ControlChange(Phase from, ControlView control, Caller by, boolean durable) {
        static ControlChange read(JsonNode n) {
            return new ControlChange(
                    new Phase(str(n, "from")),
                    ControlView.read(obj(n, "control")),
                    caller(obj(n, "by")),
                    optBool(n, "durable", true));
        }
    }

    // ------------------------------------------------------------------ actors

    /** Who an actor token is for. */
    public enum ActorKind {
        AGENT("agent"),
        HUMAN("human");

        private final String wire;

        ActorKind(String wire) {
            this.wire = wire;
        }

        /** As the runtime names it. */
        public String wire() {
            return wire;
        }

        static ActorKind read(JsonNode v) {
            String s = asStr(v, "kind");
            for (ActorKind k : values()) {
                if (k.wire.equals(s)) {
                    return k;
                }
            }
            throw new Json.Bad("unknown actor kind " + s);
        }
    }

    /**
     * The body of {@code issue_actor_token}.
     *
     * @param kind agent or person
     * @param actor the actor's id
     * @param scopes a subset of the application's own scopes
     * @param sessions restrict the token to these sessions; all of the tenant's if null
     * @param ttlS seconds the token lives
     */
    public record IssueActorToken(
            ActorKind kind, String actor, List<String> scopes, List<String> sessions, int ttlS) {
        /** Lists are copied. */
        public IssueActorToken {
            Objects.requireNonNull(kind, "kind");
            Objects.requireNonNull(actor, "actor");
            scopes = List.copyOf(scopes);
            sessions = sessions == null ? null : List.copyOf(sessions);
        }

        ObjectNode json() {
            ObjectNode o = Json.object();
            o.put("kind", kind.wire());
            o.put("actor", actor);
            o.set("scopes", stringArray(scopes));
            if (sessions != null) {
                o.set("sessions", stringArray(sessions));
            }
            o.put("ttl_s", ttlS);
            return o;
        }
    }

    /**
     * An actor token.
     *
     * @param token shown once; the runtime keeps only its SHA-256
     * @param actor the actor's id
     * @param kind agent or person
     * @param expiresInS seconds until it expires
     */
    public record ActorToken(String token, String actor, ActorKind kind, int expiresInS) {
        static ActorToken read(JsonNode n) {
            return new ActorToken(
                    str(n, "token"),
                    str(n, "actor"),
                    ActorKind.read(field(n, "kind")),
                    u32(n, "expires_in_s"));
        }

        /** The token is a credential: it is not shown. */
        @Override
        public String toString() {
            return "ActorToken[actor=" + actor + ", kind=" + kind + ", expiresInS=" + expiresInS + "]";
        }
    }

    // ------------------------------------------------------------------ runtime

    /**
     * An API version.
     *
     * @param major breaking changes
     * @param minor additions
     */
    public record ApiVersion(int major, int minor) {
        static ApiVersion read(JsonNode n) {
            return new ApiVersion(u32(n, "major"), u32(n, "minor"));
        }
    }

    /**
     * What the runtime offers.
     *
     * @param apiVersions API versions it speaks
     * @param runtimeVersion its version
     * @param engine its engine
     * @param capabilities its engine's capabilities
     * @param unsupportedOperations operations it answers with {@code unsupported_capability}
     */
    public record Capabilities(
            List<ApiVersion> apiVersions,
            String runtimeVersion,
            EngineInfo engine,
            List<String> capabilities,
            List<String> unsupportedOperations) {
        static Capabilities read(JsonNode n) {
            return new Capabilities(
                    list(n, "api_versions", ApiVersion::read),
                    str(n, "runtime_version"),
                    EngineInfo.read(obj(n, "engine")),
                    strings(n, "capabilities"),
                    strings(n, "unsupported_operations"));
        }
    }

    // ------------------------------------------------------------------ pages

    /** How far a page has loaded. */
    public enum LoadState {
        COMMITTED("committed"),
        DOM_READY("dom_ready"),
        LOADED("loaded");

        private final String wire;

        LoadState(String wire) {
            this.wire = wire;
        }

        /** As the runtime names it. */
        public String wire() {
            return wire;
        }

        static LoadState read(JsonNode v) {
            String s = asStr(v, "load_state");
            for (LoadState k : values()) {
                if (k.wire.equals(s)) {
                    return k;
                }
            }
            throw new Json.Bad("unknown load state " + s);
        }
    }

    /**
     * The state an agent checks before acting, and above all before accepting control back.
     *
     * @param tab the active tab
     * @param origin its origin, or null
     * @param url the full address, unless the page is in a sensitive state
     * @param title its title
     * @param revision the document revision; element references from another are stale
     * @param loadState how far it has loaded
     * @param focused the focused element, or null
     * @param control who controls the session
     */
    public record PageState(
            String tab,
            String origin,
            String url,
            String title,
            long revision,
            LoadState loadState,
            String focused,
            ControlView control) {
        static PageState read(JsonNode n) {
            return new PageState(
                    str(n, "tab"),
                    optStr(n, "origin"),
                    optStr(n, "url"),
                    str(n, "title"),
                    u64(n, "revision"),
                    LoadState.read(field(n, "load_state")),
                    optStr(n, "focused"),
                    ControlView.read(obj(n, "control")));
        }
    }

    /**
     * What {@code navigate} did.
     *
     * @param state the page after
     * @param httpStatus the document's HTTP status, or null
     */
    public record NavigationResult(PageState state, Integer httpStatus) {
        static NavigationResult read(JsonNode n) {
            return new NavigationResult(PageState.read(obj(n, "state")), optU32(n, "http_status"));
        }
    }

    /** How to find elements. */
    public sealed interface Locator permits Locator.Role, Locator.Label, Locator.Text, Locator.Css {
        /**
         * An accessible role and, optionally, name.
         *
         * @param role the role
         * @param name the accessible name, or null
         */
        record Role(String role, String name) implements Locator {}

        /**
         * A form control by its label text.
         *
         * @param label the label text
         */
        record Label(String label) implements Locator {}

        /**
         * Elements whose visible text contains this.
         *
         * @param text the text
         */
        record Text(String text) implements Locator {}

        /**
         * A CSS selector, evaluated in the page; no script.
         *
         * @param selector the selector
         */
        record Css(String selector) implements Locator {}

    }

    /**
     * An element's box, in CSS pixels.
     *
     * @param x left
     * @param y top
     * @param width width
     * @param height height
     */
    public record Rect(double x, double y, double width, double height) {
        static Rect read(JsonNode n) {
            return new Rect(num(n, "x"), num(n, "y"), num(n, "width"), num(n, "height"));
        }
    }

    /**
     * An element found.
     *
     * @param element its reference; stale once its document changes
     * @param tag its tag
     * @param role its accessible role, or null
     * @param name its accessible name, or null
     * @param visible whether it is visible
     * @param enabled whether it is enabled
     * @param rect its box, or null
     */
    public record ElementInfo(
            String element, String tag, String role, String name, boolean visible, boolean enabled, Rect rect) {
        static ElementInfo read(JsonNode n) {
            JsonNode rect = optObj(n, "rect");
            return new ElementInfo(
                    str(n, "element"),
                    str(n, "tag"),
                    optStr(n, "role"),
                    optStr(n, "name"),
                    bool(n, "visible"),
                    bool(n, "enabled"),
                    rect == null ? null : Rect.read(rect));
        }
    }

    /**
     * Elements found, at a document revision.
     *
     * @param revision the document revision
     * @param elements the elements
     */
    public record ElementList(long revision, List<ElementInfo> elements) {
        static ElementList read(JsonNode n) {
            return new ElementList(u64(n, "revision"), list(n, "elements", ElementInfo::read));
        }
    }

    /** A form field's value as observed. */
    public sealed interface FieldValue
            permits FieldValue.Text,
                    FieldValue.Checked,
                    FieldValue.Selected,
                    FieldValue.Redacted,
                    FieldValue.Files {
        /**
         * Text.
         *
         * @param value the text
         */
        record Text(String value) implements FieldValue {}

        /**
         * A checkbox or radio button.
         *
         * @param value whether it is checked
         */
        record Checked(boolean value) implements FieldValue {}

        /**
         * A select's chosen options.
         *
         * @param values their values
         */
        record Selected(List<String> values) implements FieldValue {
            /** The list is copied. */
            public Selected {
                values = List.copyOf(values);
            }
        }

        /**
         * Password, one-time-code and payment fields: never reported.
         *
         * @param length how many characters it holds
         */
        record Redacted(int length) implements FieldValue {}

        /**
         * A file field's chosen file names.
         *
         * @param names the names
         */
        record Files(List<String> names) implements FieldValue {
            /** The list is copied. */
            public Files {
                names = List.copyOf(names);
            }
        }

    }

    /**
     * A form field.
     *
     * @param element its reference
     * @param label its label, or null
     * @param name its name, or null
     * @param kind the control type: {@code text}, {@code email}, {@code password}, {@code
     *     checkbox}, {@code select}…
     * @param value its value (sensitive values redacted)
     * @param required whether it is required
     * @param enabled whether it is enabled
     */
    public record FieldInfo(
            String element,
            String label,
            String name,
            String kind,
            FieldValue value,
            boolean required,
            boolean enabled) {
        static FieldInfo read(JsonNode n) {
            return new FieldInfo(
                    str(n, "element"),
                    optStr(n, "label"),
                    optStr(n, "name"),
                    str(n, "kind"),
                    fieldValue(obj(n, "value")),
                    bool(n, "required"),
                    bool(n, "enabled"));
        }
    }

    /**
     * Form fields, at a document revision.
     *
     * @param revision the document revision
     * @param fields the fields
     */
    public record FieldList(long revision, List<FieldInfo> fields) {
        static FieldList read(JsonNode n) {
            return new FieldList(u64(n, "revision"), list(n, "fields", FieldInfo::read));
        }

        /**
         * The first field with this label.
         *
         * @param label the label
         * @return the field, if any
         */
        public Optional<FieldInfo> labelled(String label) {
            return fields.stream().filter(f -> label.equals(f.label())).findFirst();
        }
    }

    /**
     * What {@code verify_field} found.
     *
     * @param element the field
     * @param matches whether it holds the expected value
     * @param actual what was read, unless the field is sensitive
     */
    public record FieldVerification(String element, boolean matches, FieldValue actual) {
        static FieldVerification read(JsonNode n) {
            return new FieldVerification(
                    str(n, "element"), bool(n, "matches"), fieldValue(obj(n, "actual")));
        }
    }

    /**
     * The rendered text of the active tab.
     *
     * @param revision the document revision
     * @param text the text
     * @param truncated whether it was cut short
     */
    public record VisibleText(long revision, String text, boolean truncated) {
        static VisibleText read(JsonNode n) {
            return new VisibleText(u64(n, "revision"), str(n, "text"), bool(n, "truncated"));
        }
    }

    /**
     * A combined observation.
     *
     * @param state the page's state
     * @param elements interactive elements
     * @param fields form fields
     * @param text visible text
     */
    public record Observation(
            PageState state, List<ElementInfo> elements, List<FieldInfo> fields, VisibleText text) {
        static Observation read(JsonNode n) {
            return new Observation(
                    PageState.read(obj(n, "state")),
                    list(n, "elements", ElementInfo::read),
                    list(n, "fields", FieldInfo::read),
                    VisibleText.read(obj(n, "text")));
        }
    }

    /** Which option {@code select} chooses. */
    public sealed interface OptionChoice permits OptionChoice.ByValue, OptionChoice.ByLabel {
        /**
         * By its value.
         *
         * @param value the value
         */
        record ByValue(String value) implements OptionChoice {}

        /**
         * By its label.
         *
         * @param label the label
         */
        record ByLabel(String label) implements OptionChoice {}

    }

    /** How far an input operation got. */
    public sealed interface Completion permits Completion.Done, Completion.Partial {
        /** All of it. */
        record Done() implements Completion {}

        /**
         * Stopped by a control change or cancellation part-way.
         *
         * @param stepsDone steps delivered
         * @param stepsTotal steps asked for
         */
        record Partial(int stepsDone, int stepsTotal) implements Completion {}

    }

    /**
     * What an input operation did.
     *
     * @param state the page after
     * @param completed how far it got
     */
    public record ActionResult(PageState state, Completion completed) {
        static ActionResult read(JsonNode n) {
            return new ActionResult(PageState.read(obj(n, "state")), completion(obj(n, "completed")));
        }
    }

    /** A condition {@code wait_for_condition} waits for. */
    public sealed interface WaitCondition
            permits WaitCondition.Load,
                    WaitCondition.Element,
                    WaitCondition.ElementGone,
                    WaitCondition.TextContains,
                    WaitCondition.Origin {
        /**
         * The page has loaded this far.
         *
         * @param state the load state
         */
        record Load(LoadState state) implements WaitCondition {}

        /**
         * An element is there.
         *
         * @param locator how to find it
         */
        record Element(Locator locator) implements WaitCondition {}

        /**
         * An element is gone.
         *
         * @param locator how to find it
         */
        record ElementGone(Locator locator) implements WaitCondition {}

        /**
         * The visible text contains this.
         *
         * @param contains the text
         */
        record TextContains(String contains) implements WaitCondition {}

        /**
         * The page is at this origin.
         *
         * @param origin the origin
         */
        record Origin(String origin) implements WaitCondition {}

    }

    // ------------------------------------------------------------------ streams and input

    /** A frame's image format. */
    public enum ImageFormat {
        PNG("png"),
        JPEG("jpeg");

        private final String wire;

        ImageFormat(String wire) {
            this.wire = wire;
        }

        /** As the runtime names it. */
        public String wire() {
            return wire;
        }

        static ImageFormat read(JsonNode v) {
            String s = asStr(v, "format");
            for (ImageFormat k : values()) {
                if (k.wire.equals(s)) {
                    return k;
                }
            }
            throw new Json.Bad("unknown image format " + s);
        }
    }

    /**
     * What {@code start_stream} gives: a stream to open, once, with the same credential.
     *
     * @param stream the stream
     * @param eventsPath same host, same bearer token, {@code text/event-stream}
     */
    public record StreamTicket(String stream, String eventsPath) {
        static StreamTicket read(JsonNode n) {
            return new StreamTicket(str(n, "stream"), str(n, "events_path"));
        }
    }

    /**
     * One picture of the page. Latest wins: a slow viewer skips frames.
     *
     * @param seq its sequence number
     * @param viewportRevision input aimed at this frame carries this
     * @param width pixels
     * @param height pixels
     * @param format the image format
     * @param data the image, Base64
     */
    public record Frame(long seq, long viewportRevision, int width, int height, ImageFormat format, String data) {
        /**
         * The image's bytes.
         *
         * @return the bytes, or empty if {@code data} is not Base64
         */
        public Optional<byte[]> image() {
            try {
                return Optional.of(Base64.getDecoder().decode(data));
            } catch (IllegalArgumentException e) {
                return Optional.empty();
            }
        }

        static Frame read(JsonNode n) {
            return new Frame(
                    u64(n, "seq"),
                    u64(n, "viewport_revision"),
                    u32(n, "width"),
                    u32(n, "height"),
                    ImageFormat.read(field(n, "format")),
                    str(n, "data"));
        }
    }

    /** One event on a stream. */
    public sealed interface StreamMessage
            permits StreamMessage.FrameMessage,
                    StreamMessage.ControlMessage,
                    StreamMessage.Revoked,
                    StreamMessage.Ended,
                    StreamMessage.Other {
        /**
         * A frame.
         *
         * @param frame the frame
         */
        record FrameMessage(Frame frame) implements StreamMessage {}

        /**
         * Control changed.
         *
         * @param control the control state now
         */
        record ControlMessage(ControlView control) implements StreamMessage {}

        /**
         * Media for this viewer stopped (private mode, permission change). The stream ends.
         *
         * @param reason why
         */
        record Revoked(String reason) implements StreamMessage {}

        /** The session ended. The stream ends. */
        record Ended() implements StreamMessage {}

        /**
         * A type this client does not know.
         *
         * @param type the type as the runtime sent it
         */
        record Other(String type) implements StreamMessage {}

    }

    /** A pointer event's kind. */
    public enum PointerKind {
        MOVE("move"),
        DOWN("down"),
        UP("up"),
        WHEEL("wheel");

        private final String wire;

        PointerKind(String wire) {
            this.wire = wire;
        }

        /** As the runtime names it. */
        public String wire() {
            return wire;
        }
    }

    /** A mouse button. */
    public enum MouseButton {
        NONE("none"),
        LEFT("left"),
        MIDDLE("middle"),
        RIGHT("right");

        private final String wire;

        MouseButton(String wire) {
            this.wire = wire;
        }

        /** As the runtime names it. */
        public String wire() {
            return wire;
        }
    }

    /**
     * Pointer input, in CSS pixels of the frame it is aimed at.
     *
     * @param kind move, down, up or wheel
     * @param x horizontal position
     * @param y vertical position
     * @param button the button
     * @param clickCount 1 for a click, 2 for a double click
     * @param deltaX wheel, horizontal
     * @param deltaY wheel, vertical
     * @param modifiers modifier keys, as bits
     */
    public record PointerEvent(
            PointerKind kind,
            double x,
            double y,
            MouseButton button,
            int clickCount,
            double deltaX,
            double deltaY,
            int modifiers) {
        /**
         * The pointer moves to {@code (x, y)}.
         *
         * @param x horizontal position
         * @param y vertical position
         * @return the event
         */
        public static PointerEvent move(double x, double y) {
            return new PointerEvent(PointerKind.MOVE, x, y, MouseButton.NONE, 0, 0, 0, 0);
        }

        ObjectNode json() {
            ObjectNode o = Json.object();
            o.put("kind", kind.wire());
            o.put("x", x);
            o.put("y", y);
            o.put("button", button.wire());
            o.put("click_count", clickCount);
            o.put("delta_x", deltaX);
            o.put("delta_y", deltaY);
            o.put("modifiers", modifiers);
            return o;
        }
    }

    /** Keyboard input. */
    public sealed interface KeyEvent permits KeyEvent.Down, KeyEvent.Up, KeyEvent.Text, KeyEvent.Compose {
        /**
         * A key goes down.
         *
         * @param key the key's value, as {@code KeyboardEvent.key}
         * @param code the physical key, as {@code KeyboardEvent.code}
         * @param modifiers modifier keys, as bits
         */
        record Down(String key, String code, int modifiers) implements KeyEvent {}

        /**
         * A key comes up.
         *
         * @param key the key's value
         * @param code the physical key
         * @param modifiers modifier keys, as bits
         */
        record Up(String key, String code, int modifiers) implements KeyEvent {}

        /**
         * Committed text, after composition or pasted by the person.
         *
         * @param text the text
         */
        record Text(String text) implements KeyEvent {}

        /**
         * Composition in progress.
         *
         * @param text the text so far
         * @param selectionStart where the selection starts
         * @param selectionEnd where it ends
         */
        record Compose(String text, int selectionStart, int selectionEnd) implements KeyEvent {}

    }

    /**
     * Input the runtime accepted.
     *
     * @param seq the sequence number it carried
     * @param delivered how many events reached the page
     */
    public record InputAccepted(long seq, int delivered) {
        static InputAccepted read(JsonNode n) {
            return new InputAccepted(u64(n, "seq"), u32(n, "delivered"));
        }
    }

    // ------------------------------------------------------------------ bodies of the sum types
    //
    // Kept here, not in the interfaces: an interface's methods are public, and Jackson's types stay
    // out of this client's API.

    static Caller caller(JsonNode n) {
        String kind = str(n, "kind");
        return switch (kind) {
            case "application" -> new Caller.Application();
            case "agent" -> new Caller.Agent(str(n, "id"));
            case "human" -> new Caller.Human(str(n, "id"));
            case "system" -> new Caller.System();
            default -> new Caller.Other(kind);
        };
    }

    static ObjectNode json(RequestControl r) {
        ObjectNode o = Json.object();
        if (r instanceof RequestControl.Take t) {
            o.put("action", "take");
            o.put("private", t.isPrivate());
        } else if (r instanceof RequestControl.Intervention i) {
            o.put("action", "intervention");
            if (i.reason() != null) {
                o.put("reason", i.reason());
            }
        } else {
            o.put("action", "acknowledge");
        }
        return o;
    }

    static ObjectNode json(TransferControl t) {
        ObjectNode o = Json.object();
        if (t instanceof TransferControl.Assign a) {
            o.put("action", "assign");
            o.put("agent", a.agent());
        } else if (t instanceof TransferControl.Offer f) {
            o.put("action", "offer");
            o.put("agent", f.agent());
        } else if (t instanceof TransferControl.Accept a) {
            o.put("action", "accept");
            o.put("epoch", a.epoch());
        } else if (t instanceof TransferControl.Withdraw) {
            o.put("action", "withdraw");
        } else {
            o.put("action", "reconnect");
        }
        return o;
    }

    static ObjectNode json(Locator l) {
        ObjectNode o = Json.object();
        if (l instanceof Locator.Role r) {
            ArrayNode pair = o.putArray("role");
            pair.add(r.role());
            if (r.name() == null) {
                pair.addNull();
            } else {
                pair.add(r.name());
            }
        } else if (l instanceof Locator.Label b) {
            o.put("label", b.label());
        } else if (l instanceof Locator.Text t) {
            o.put("text", t.text());
        } else if (l instanceof Locator.Css c) {
            o.put("css", c.selector());
        }
        return o;
    }

    static ObjectNode json(FieldValue v) {
        ObjectNode o = Json.object();
        if (v instanceof FieldValue.Text t) {
            o.put("kind", "text");
            o.put("value", t.value());
        } else if (v instanceof FieldValue.Checked c) {
            o.put("kind", "checked");
            o.put("value", c.value());
        } else if (v instanceof FieldValue.Selected s) {
            o.put("kind", "selected");
            o.set("value", stringArray(s.values()));
        } else if (v instanceof FieldValue.Redacted r) {
            o.put("kind", "redacted");
            o.putObject("value").put("length", r.length());
        } else if (v instanceof FieldValue.Files f) {
            o.put("kind", "files");
            o.set("value", stringArray(f.names()));
        }
        return o;
    }

    static FieldValue fieldValue(JsonNode n) {
        String kind = str(n, "kind");
        return switch (kind) {
            case "text" -> new FieldValue.Text(str(n, "value"));
            case "checked" -> new FieldValue.Checked(bool(n, "value"));
            case "selected" -> new FieldValue.Selected(strings(n, "value"));
            case "redacted" -> new FieldValue.Redacted(u32(obj(n, "value"), "length"));
            case "files" -> new FieldValue.Files(strings(n, "value"));
            default -> throw new Json.Bad("unknown field value kind " + kind);
        };
    }

    static ObjectNode json(OptionChoice c) {
        ObjectNode o = Json.object();
        if (c instanceof OptionChoice.ByValue v) {
            o.put("value", v.value());
        } else if (c instanceof OptionChoice.ByLabel l) {
            o.put("label", l.label());
        }
        return o;
    }

    static Completion completion(JsonNode n) {
        return "done".equals(str(n, "status"))
                ? new Completion.Done()
                : new Completion.Partial(u32(n, "steps_done"), u32(n, "steps_total"));
    }

    static ObjectNode json(WaitCondition w) {
        ObjectNode o = Json.object();
        if (w instanceof WaitCondition.Load l) {
            o.put("until", "load");
            o.put("state", l.state().wire());
        } else if (w instanceof WaitCondition.Element e) {
            o.put("until", "element");
            o.set("locator", json(e.locator()));
        } else if (w instanceof WaitCondition.ElementGone g) {
            o.put("until", "element_gone");
            o.set("locator", json(g.locator()));
        } else if (w instanceof WaitCondition.TextContains t) {
            o.put("until", "text");
            o.put("contains", t.contains());
        } else if (w instanceof WaitCondition.Origin r) {
            o.put("until", "origin");
            o.put("origin", r.origin());
        }
        return o;
    }

    static StreamMessage streamMessage(JsonNode n) {
        String type = str(n, "type");
        return switch (type) {
            case "frame" -> new StreamMessage.FrameMessage(Frame.read(n));
            case "control" -> new StreamMessage.ControlMessage(ControlView.read(obj(n, "control")));
            case "revoked" -> new StreamMessage.Revoked(str(n, "reason"));
            case "ended" -> new StreamMessage.Ended();
            default -> new StreamMessage.Other(type);
        };
    }

    static ObjectNode json(KeyEvent k) {
        ObjectNode o = Json.object();
        if (k instanceof KeyEvent.Down d) {
            o.put("kind", "down");
            o.put("key", d.key());
            o.put("code", d.code());
            o.put("modifiers", d.modifiers());
        } else if (k instanceof KeyEvent.Up u) {
            o.put("kind", "up");
            o.put("key", u.key());
            o.put("code", u.code());
            o.put("modifiers", u.modifiers());
        } else if (k instanceof KeyEvent.Text t) {
            o.put("kind", "text");
            o.put("text", t.text());
        } else if (k instanceof KeyEvent.Compose c) {
            o.put("kind", "compose");
            o.put("text", c.text());
            o.put("selection_start", c.selectionStart());
            o.put("selection_end", c.selectionEnd());
        }
        return o;
    }
}
