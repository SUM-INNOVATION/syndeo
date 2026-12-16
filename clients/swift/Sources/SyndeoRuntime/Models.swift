import Foundation

// Request and response bodies of API v1, as `syndeo-runtime-core`'s
// `model.rs` defines them. Requests refuse unknown fields, so these encode
// only what the server knows; optional fields left nil are omitted.

public typealias SessionID = String
public typealias ActorID = String
public typealias TabID = String
public typealias StreamID = String
/// An element reference; it goes stale when its document changes.
public typealias ElementRef = String
/// The control epoch: it rises at every change of who may act.
public typealias Epoch = UInt64
public typealias DocRevision = UInt64

// MARK: - Open enumerations

/// A control phase. Phases this client does not know still decode.
public struct Phase: RawRepresentable, Hashable, Codable, Sendable, CustomStringConvertible {
    public let rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public var description: String { rawValue }

    public static let paused = Phase(rawValue: "paused")
    public static let agentControlled = Phase(rawValue: "agent_controlled")
    public static let humanInterventionRequested = Phase(rawValue: "human_intervention_requested")
    public static let waitingForHuman = Phase(rawValue: "waiting_for_human")
    public static let humanControlled = Phase(rawValue: "human_controlled")
    public static let resumeRequested = Phase(rawValue: "resume_requested")
    public static let disconnected = Phase(rawValue: "disconnected")
    public static let completed = Phase(rawValue: "completed")
    public static let failed = Phase(rawValue: "failed")
    public static let terminated = Phase(rawValue: "terminated")
}

/// A session's lifecycle, separate from who controls it.
public struct Lifecycle: RawRepresentable, Hashable, Codable, Sendable, CustomStringConvertible {
    public let rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public var description: String { rawValue }

    public static let created = Lifecycle(rawValue: "created")
    public static let starting = Lifecycle(rawValue: "starting")
    public static let running = Lifecycle(rawValue: "running")
    public static let frozen = Lifecycle(rawValue: "frozen")
    public static let hibernated = Lifecycle(rawValue: "hibernated")
    public static let crashed = Lifecycle(rawValue: "crashed")
    public static let closed = Lifecycle(rawValue: "closed")
    public static let failed = Lifecycle(rawValue: "failed")
    public static let deleted = Lifecycle(rawValue: "deleted")
}

// MARK: - Sessions

public enum ProfileKind: String, Codable, Sendable {
    /// Deleted when the session closes.
    case ephemeral
    /// Kept until the session is deleted.
    case persistent
}

public struct Viewport: Codable, Sendable, Equatable {
    public var width: UInt32
    public var height: UInt32
    /// Device pixels per CSS pixel, 1.0 to 3.0.
    public var scale: Double

    public init(width: UInt32 = 1280, height: UInt32 = 800, scale: Double = 1.0) {
        self.width = width
        self.height = height
        self.scale = scale
    }
}

/// Which destinations a session's browser may reach; enforced in the
/// runtime's egress proxy.
public struct NetworkPolicy: Codable, Sendable, Equatable {
    public var allowOrigins: [String]
    public var denyOrigins: [String]
    public var downloads: Bool

    public init(allowOrigins: [String] = [], denyOrigins: [String] = [], downloads: Bool = false) {
        self.allowOrigins = allowOrigins
        self.denyOrigins = denyOrigins
        self.downloads = downloads
    }

    enum CodingKeys: String, CodingKey {
        case allowOrigins = "allow_origins"
        case denyOrigins = "deny_origins"
        case downloads
    }
}

public struct CreateSession: Codable, Sendable, Equatable {
    public var profile: ProfileKind
    public var viewport: Viewport?
    public var network: NetworkPolicy?
    /// For the application's own use; never interpreted.
    public var label: String?
    /// BCP 47, for example `en-US`.
    public var locale: String?
    public var idleTimeoutS: UInt32?
    /// Start the browser at once (the runtime's default) rather than on
    /// `open_session`.
    public var open: Bool?

    public init(
        profile: ProfileKind, viewport: Viewport? = nil, network: NetworkPolicy? = nil,
        label: String? = nil, locale: String? = nil, idleTimeoutS: UInt32? = nil, open: Bool? = nil
    ) {
        self.profile = profile
        self.viewport = viewport
        self.network = network
        self.label = label
        self.locale = locale
        self.idleTimeoutS = idleTimeoutS
        self.open = open
    }

    enum CodingKeys: String, CodingKey {
        case profile, viewport, network, label, locale, open
        case idleTimeoutS = "idle_timeout_s"
    }
}

public struct EngineInfo: Codable, Sendable, Equatable {
    /// `mock` is the deterministic test provider, never a browser.
    public let name: String
    public let version: String
    /// Whether the engine's own sandbox is verified active.
    public let sandboxed: Bool
}

public struct SessionInfo: Codable, Sendable, Equatable {
    public let id: SessionID
    public let profile: ProfileKind
    public let lifecycle: Lifecycle
    public let control: ControlView
    public let viewport: Viewport
    public let network: NetworkPolicy
    public let label: String?
    public let createdAt: String
    public let engine: EngineInfo
    public let restarts: UInt32

    enum CodingKeys: String, CodingKey {
        case id, profile, lifecycle, control, viewport, network, label, engine, restarts
        case createdAt = "created_at"
    }
}

public struct SessionList: Codable, Sendable, Equatable {
    public let sessions: [SessionInfo]
}

/// What `delete_session` removed.
public struct DeletionReport: Codable, Sendable, Equatable {
    public let session: SessionID
    public let profileRemoved: Bool
    public let downloadsRemoved: Bool
    public let mediaBuffersDropped: Bool
    public let idempotencyRecordsRemoved: UInt32
    public let auditRetainedDays: UInt32

    enum CodingKeys: String, CodingKey {
        case session
        case profileRemoved = "profile_removed"
        case downloadsRemoved = "downloads_removed"
        case mediaBuffersDropped = "media_buffers_dropped"
        case idempotencyRecordsRemoved = "idempotency_records_removed"
        case auditRetainedDays = "audit_retained_days"
    }
}

public struct SessionStatus: Codable, Sendable, Equatable {
    public let session: SessionID
    public let lifecycle: Lifecycle
    public let control: ControlView
    public let browserAlive: Bool
    public let restarts: UInt32
    /// False while the runtime cannot record the session's state.
    public let stateDurable: Bool

    enum CodingKeys: String, CodingKey {
        case session, lifecycle, control, restarts
        case browserAlive = "browser_alive"
        case stateDurable = "state_durable"
    }

    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        session = try c.decode(SessionID.self, forKey: .session)
        lifecycle = try c.decode(Lifecycle.self, forKey: .lifecycle)
        control = try c.decode(ControlView.self, forKey: .control)
        browserAlive = try c.decode(Bool.self, forKey: .browserAlive)
        restarts = try c.decode(UInt32.self, forKey: .restarts)
        stateDurable = try c.decodeIfPresent(Bool.self, forKey: .stateDurable) ?? true
    }
}

// MARK: - Control

/// Who acted: the application, an agent, a person, or the runtime itself.
public enum Caller: Codable, Sendable, Hashable {
    case application
    case agent(ActorID)
    case human(ActorID)
    case system
    /// A kind this client does not know.
    case other(String)

    enum CodingKeys: String, CodingKey { case kind, id }

    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let kind = try c.decode(String.self, forKey: .kind)
        switch kind {
        case "application": self = .application
        case "agent": self = .agent(try c.decode(ActorID.self, forKey: .id))
        case "human": self = .human(try c.decode(ActorID.self, forKey: .id))
        case "system": self = .system
        default: self = .other(kind)
        }
    }

    public func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .application: try c.encode("application", forKey: .kind)
        case .agent(let id):
            try c.encode("agent", forKey: .kind)
            try c.encode(id, forKey: .id)
        case .human(let id):
            try c.encode("human", forKey: .kind)
            try c.encode(id, forKey: .id)
        case .system: try c.encode("system", forKey: .kind)
        case .other(let kind): try c.encode(kind, forKey: .kind)
        }
    }
}

/// Control state as the runtime reports it.
public struct ControlView: Codable, Sendable, Equatable {
    public let phase: Phase
    public let epoch: Epoch
    public let holder: Caller?
    public let offeredTo: ActorID?
    /// A person is acting privately: agents and the application see nothing.
    public let isPrivate: Bool
    public let agentObservation: Bool

    enum CodingKeys: String, CodingKey {
        case phase, epoch, holder
        case offeredTo = "offered_to"
        case isPrivate = "private"
        case agentObservation = "agent_observation"
    }
}

/// The body of `request_control`.
public enum RequestControl: Encodable, Sendable, Equatable {
    /// A person takes control now, privately if asked.
    case take(isPrivate: Bool)
    /// A person has seen an intervention request.
    case acknowledge
    /// An agent or the application asks for a person.
    case intervention(reason: String?)

    enum CodingKeys: String, CodingKey { case action, `private`, reason }

    public func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .take(let isPrivate):
            try c.encode("take", forKey: .action)
            try c.encode(isPrivate, forKey: .private)
        case .acknowledge:
            try c.encode("acknowledge", forKey: .action)
        case .intervention(let reason):
            try c.encode("intervention", forKey: .action)
            try c.encodeIfPresent(reason, forKey: .reason)
        }
    }
}

/// The body of `transfer_control`.
public enum TransferControl: Encodable, Sendable, Equatable {
    /// The application gives a paused session to an agent.
    case assign(agent: ActorID)
    /// A person offers control to an agent.
    case offer(agent: ActorID)
    case withdraw
    /// The offered agent accepts, at the epoch it verified the page at.
    case accept(epoch: Epoch)
    /// The disconnected holder resumes.
    case reconnect

    enum CodingKeys: String, CodingKey { case action, agent, epoch }

    public func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .assign(let agent):
            try c.encode("assign", forKey: .action)
            try c.encode(agent, forKey: .agent)
        case .offer(let agent):
            try c.encode("offer", forKey: .action)
            try c.encode(agent, forKey: .agent)
        case .withdraw:
            try c.encode("withdraw", forKey: .action)
        case .accept(let epoch):
            try c.encode("accept", forKey: .action)
            try c.encode(epoch, forKey: .epoch)
        case .reconnect:
            try c.encode("reconnect", forKey: .action)
        }
    }
}

public struct ControlChange: Codable, Sendable, Equatable {
    public let from: Phase
    public let control: ControlView
    public let by: Caller
    /// Whether the new control state is on disk.
    public let durable: Bool

    enum CodingKeys: String, CodingKey { case from, control, by, durable }

    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        from = try c.decode(Phase.self, forKey: .from)
        control = try c.decode(ControlView.self, forKey: .control)
        by = try c.decode(Caller.self, forKey: .by)
        durable = try c.decodeIfPresent(Bool.self, forKey: .durable) ?? true
    }
}

// MARK: - Actors

public enum ActorKind: String, Codable, Sendable {
    case agent
    case human
}

public struct IssueActorToken: Codable, Sendable, Equatable {
    public var kind: ActorKind
    public var actor: ActorID
    /// A subset of the application's own scopes.
    public var scopes: [String]
    /// Restrict the token to these sessions; all of the tenant's if nil.
    public var sessions: [SessionID]?
    public var ttlS: UInt32

    public init(kind: ActorKind, actor: ActorID, scopes: [String], sessions: [SessionID]? = nil, ttlS: UInt32) {
        self.kind = kind
        self.actor = actor
        self.scopes = scopes
        self.sessions = sessions
        self.ttlS = ttlS
    }

    enum CodingKeys: String, CodingKey {
        case kind, actor, scopes, sessions
        case ttlS = "ttl_s"
    }
}

public struct ActorToken: Codable, Sendable, Equatable {
    /// Shown once; the runtime keeps only its SHA-256.
    public let token: String
    public let actor: ActorID
    public let kind: ActorKind
    public let expiresInS: UInt32

    enum CodingKeys: String, CodingKey {
        case token, actor, kind
        case expiresInS = "expires_in_s"
    }
}

// MARK: - Runtime

public struct APIVersion: Codable, Sendable, Equatable {
    public let major: UInt16
    public let minor: UInt16
}

public struct Capabilities: Codable, Sendable, Equatable {
    public let apiVersions: [APIVersion]
    public let runtimeVersion: String
    public let engine: EngineInfo
    public let capabilities: [String]
    /// Operations this runtime answers with `unsupported_capability`.
    public let unsupportedOperations: [String]

    enum CodingKeys: String, CodingKey {
        case engine, capabilities
        case apiVersions = "api_versions"
        case runtimeVersion = "runtime_version"
        case unsupportedOperations = "unsupported_operations"
    }
}

// MARK: - Pages

public enum LoadState: String, Codable, Sendable {
    case committed
    case domReady = "dom_ready"
    case loaded
}

/// The state an agent checks before acting, and above all before accepting
/// control back.
public struct PageState: Codable, Sendable, Equatable {
    public let tab: TabID
    public let origin: String?
    /// The full address, unless the page is in a sensitive state.
    public let url: String?
    public let title: String
    public let revision: DocRevision
    public let loadState: LoadState
    public let focused: ElementRef?
    public let control: ControlView

    enum CodingKeys: String, CodingKey {
        case tab, origin, url, title, revision, focused, control
        case loadState = "load_state"
    }
}

public struct NavigationResult: Codable, Sendable, Equatable {
    public let state: PageState
    public let httpStatus: UInt16?

    enum CodingKeys: String, CodingKey {
        case state
        case httpStatus = "http_status"
    }
}

/// How to find elements.
public enum Locator: Codable, Sendable, Equatable {
    /// Accessible role and, optionally, name.
    case role(String, name: String?)
    /// A form control by its label text.
    case label(String)
    /// Elements whose visible text contains this.
    case text(String)
    /// A CSS selector, evaluated in the page; no script.
    case css(String)

    enum CodingKeys: String, CodingKey { case role, label, text, css }

    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        if var role = try? c.nestedUnkeyedContainer(forKey: .role) {
            let r = try role.decode(String.self)
            let name = try role.decodeIfPresent(String.self)
            self = .role(r, name: name)
        } else if let l = try c.decodeIfPresent(String.self, forKey: .label) {
            self = .label(l)
        } else if let t = try c.decodeIfPresent(String.self, forKey: .text) {
            self = .text(t)
        } else {
            self = .css(try c.decode(String.self, forKey: .css))
        }
    }

    public func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .role(let role, let name):
            var pair = c.nestedUnkeyedContainer(forKey: .role)
            try pair.encode(role)
            if let name { try pair.encode(name) } else { try pair.encodeNil() }
        case .label(let l): try c.encode(l, forKey: .label)
        case .text(let t): try c.encode(t, forKey: .text)
        case .css(let s): try c.encode(s, forKey: .css)
        }
    }
}

public struct Rect: Codable, Sendable, Equatable {
    public let x: Double
    public let y: Double
    public let width: Double
    public let height: Double
}

public struct ElementInfo: Codable, Sendable, Equatable {
    public let element: ElementRef
    public let tag: String
    public let role: String?
    public let name: String?
    public let visible: Bool
    public let enabled: Bool
    public let rect: Rect?
}

public struct ElementList: Codable, Sendable, Equatable {
    public let revision: DocRevision
    public let elements: [ElementInfo]
}

/// A form field's value as observed.
public enum FieldValue: Codable, Sendable, Equatable {
    case text(String)
    case checked(Bool)
    case selected([String])
    /// Password, one-time-code and payment fields: never reported.
    case redacted(length: UInt32)
    case files([String])

    enum CodingKeys: String, CodingKey { case kind, value }
    enum RedactedKeys: String, CodingKey { case length }

    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        switch try c.decode(String.self, forKey: .kind) {
        case "text": self = .text(try c.decode(String.self, forKey: .value))
        case "checked": self = .checked(try c.decode(Bool.self, forKey: .value))
        case "selected": self = .selected(try c.decode([String].self, forKey: .value))
        case "redacted":
            let r = try c.nestedContainer(keyedBy: RedactedKeys.self, forKey: .value)
            self = .redacted(length: try r.decode(UInt32.self, forKey: .length))
        case "files": self = .files(try c.decode([String].self, forKey: .value))
        case let other:
            throw DecodingError.dataCorruptedError(
                forKey: .kind, in: c, debugDescription: "unknown field value kind \(other)")
        }
    }

    public func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .text(let t):
            try c.encode("text", forKey: .kind)
            try c.encode(t, forKey: .value)
        case .checked(let b):
            try c.encode("checked", forKey: .kind)
            try c.encode(b, forKey: .value)
        case .selected(let s):
            try c.encode("selected", forKey: .kind)
            try c.encode(s, forKey: .value)
        case .redacted(let length):
            try c.encode("redacted", forKey: .kind)
            var r = c.nestedContainer(keyedBy: RedactedKeys.self, forKey: .value)
            try r.encode(length, forKey: .length)
        case .files(let f):
            try c.encode("files", forKey: .kind)
            try c.encode(f, forKey: .value)
        }
    }
}

public struct FieldInfo: Codable, Sendable, Equatable {
    public let element: ElementRef
    public let label: String?
    public let name: String?
    /// The control type: `text`, `email`, `password`, `checkbox`, `select`…
    public let kind: String
    public let value: FieldValue
    public let required: Bool
    public let enabled: Bool
}

public struct FieldList: Codable, Sendable, Equatable {
    public let revision: DocRevision
    public let fields: [FieldInfo]
}

public struct FieldVerification: Codable, Sendable, Equatable {
    public let element: ElementRef
    public let matches: Bool
    /// What was read, unless the field is sensitive.
    public let actual: FieldValue
}

public struct VisibleText: Codable, Sendable, Equatable {
    public let revision: DocRevision
    public let text: String
    public let truncated: Bool
}

public struct Observation: Codable, Sendable, Equatable {
    public let state: PageState
    public let elements: [ElementInfo]
    public let fields: [FieldInfo]
    public let text: VisibleText
}

public enum OptionChoice: Codable, Sendable, Equatable {
    case value(String)
    case label(String)

    enum CodingKeys: String, CodingKey { case value, label }

    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        if let v = try c.decodeIfPresent(String.self, forKey: .value) {
            self = .value(v)
        } else {
            self = .label(try c.decode(String.self, forKey: .label))
        }
    }

    public func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .value(let v): try c.encode(v, forKey: .value)
        case .label(let l): try c.encode(l, forKey: .label)
        }
    }
}

/// How far an input operation got.
public enum Completion: Codable, Sendable, Equatable {
    case done
    /// Stopped by a control change or cancellation part-way.
    case partial(stepsDone: UInt32, stepsTotal: UInt32)

    enum CodingKeys: String, CodingKey {
        case status
        case stepsDone = "steps_done"
        case stepsTotal = "steps_total"
    }

    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        switch try c.decode(String.self, forKey: .status) {
        case "done": self = .done
        default:
            self = .partial(
                stepsDone: try c.decode(UInt32.self, forKey: .stepsDone),
                stepsTotal: try c.decode(UInt32.self, forKey: .stepsTotal))
        }
    }

    public func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .done: try c.encode("done", forKey: .status)
        case .partial(let done, let total):
            try c.encode("partial", forKey: .status)
            try c.encode(done, forKey: .stepsDone)
            try c.encode(total, forKey: .stepsTotal)
        }
    }
}

public struct ActionResult: Codable, Sendable, Equatable {
    public let state: PageState
    public let completed: Completion
}

// MARK: - Streams and input

public enum ImageFormat: String, Codable, Sendable {
    case png
    case jpeg
}

public struct StreamTicket: Codable, Sendable, Equatable {
    public let stream: StreamID
    /// Same host, same bearer token, `text/event-stream`.
    public let eventsPath: String

    enum CodingKeys: String, CodingKey {
        case stream
        case eventsPath = "events_path"
    }
}

/// One picture of the page. Latest wins: a slow viewer skips frames.
public struct Frame: Codable, Sendable, Equatable {
    public let seq: UInt64
    /// Input aimed at this frame carries this.
    public let viewportRevision: UInt64
    public let width: UInt32
    public let height: UInt32
    public let format: ImageFormat
    /// Base64.
    public let data: String

    /// The image's bytes.
    public var image: Data? { Data(base64Encoded: data) }

    enum CodingKeys: String, CodingKey {
        case seq, width, height, format, data
        case viewportRevision = "viewport_revision"
    }
}

/// One event on a stream.
public enum StreamMessage: Decodable, Sendable, Equatable {
    case frame(Frame)
    case control(ControlView)
    /// Media for this viewer stopped (private mode, permission change).
    case revoked(reason: String)
    case ended
    /// A type this client does not know.
    case other(String)

    enum CodingKeys: String, CodingKey { case type, control, reason }

    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let type = try c.decode(String.self, forKey: .type)
        switch type {
        case "frame": self = .frame(try Frame(from: decoder))
        case "control": self = .control(try c.decode(ControlView.self, forKey: .control))
        case "revoked": self = .revoked(reason: try c.decode(String.self, forKey: .reason))
        case "ended": self = .ended
        default: self = .other(type)
        }
    }
}

public enum PointerKind: String, Codable, Sendable {
    case move, down, up, wheel
}

public enum MouseButton: String, Codable, Sendable {
    case none, left, middle, right
}

public struct PointerEvent: Codable, Sendable, Equatable {
    public var kind: PointerKind
    /// In CSS pixels of the frame the input is aimed at.
    public var x: Double
    public var y: Double
    public var button: MouseButton
    public var clickCount: UInt8
    public var deltaX: Double
    public var deltaY: Double
    public var modifiers: UInt8

    public init(
        kind: PointerKind, x: Double, y: Double, button: MouseButton = .none, clickCount: UInt8 = 0,
        deltaX: Double = 0, deltaY: Double = 0, modifiers: UInt8 = 0
    ) {
        self.kind = kind
        self.x = x
        self.y = y
        self.button = button
        self.clickCount = clickCount
        self.deltaX = deltaX
        self.deltaY = deltaY
        self.modifiers = modifiers
    }

    enum CodingKeys: String, CodingKey {
        case kind, x, y, button, modifiers
        case clickCount = "click_count"
        case deltaX = "delta_x"
        case deltaY = "delta_y"
    }
}

public enum KeyEvent: Codable, Sendable, Equatable {
    case down(key: String, code: String, modifiers: UInt8)
    case up(key: String, code: String, modifiers: UInt8)
    /// Committed text, after composition or pasted by the person.
    case text(String)
    /// Composition in progress.
    case compose(text: String, selectionStart: UInt32, selectionEnd: UInt32)

    enum CodingKeys: String, CodingKey {
        case kind, key, code, modifiers, text
        case selectionStart = "selection_start"
        case selectionEnd = "selection_end"
    }

    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        switch try c.decode(String.self, forKey: .kind) {
        case "down":
            self = .down(
                key: try c.decode(String.self, forKey: .key), code: try c.decode(String.self, forKey: .code),
                modifiers: try c.decodeIfPresent(UInt8.self, forKey: .modifiers) ?? 0)
        case "up":
            self = .up(
                key: try c.decode(String.self, forKey: .key), code: try c.decode(String.self, forKey: .code),
                modifiers: try c.decodeIfPresent(UInt8.self, forKey: .modifiers) ?? 0)
        case "text": self = .text(try c.decode(String.self, forKey: .text))
        default:
            self = .compose(
                text: try c.decode(String.self, forKey: .text),
                selectionStart: try c.decode(UInt32.self, forKey: .selectionStart),
                selectionEnd: try c.decode(UInt32.self, forKey: .selectionEnd))
        }
    }

    public func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .down(let key, let code, let modifiers), .up(let key, let code, let modifiers):
            if case .down = self {
                try c.encode("down", forKey: .kind)
            } else {
                try c.encode("up", forKey: .kind)
            }
            try c.encode(key, forKey: .key)
            try c.encode(code, forKey: .code)
            try c.encode(modifiers, forKey: .modifiers)
        case .text(let text):
            try c.encode("text", forKey: .kind)
            try c.encode(text, forKey: .text)
        case .compose(let text, let start, let end):
            try c.encode("compose", forKey: .kind)
            try c.encode(text, forKey: .text)
            try c.encode(start, forKey: .selectionStart)
            try c.encode(end, forKey: .selectionEnd)
        }
    }
}

public struct InputAccepted: Codable, Sendable, Equatable {
    public let seq: UInt64
    public let delivered: UInt32
}
