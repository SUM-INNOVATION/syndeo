import Foundation

/// An answer: status, body, and the session's control epoch if reported.
public struct Answer: Sendable {
    public let status: Int
    /// `Syndeo-Control-Epoch`, on every answer that concerns a session.
    public let epoch: Epoch?
    public let body: Data

    /// The body as `T`.
    public func decode<T: Decodable>(_ type: T.Type = T.self) throws -> T {
        do {
            return try JSONDecoder().decode(T.self, from: body.isEmpty ? Data("null".utf8) : body)
        } catch {
            throw RuntimeError.unexpected("\(T.self): \(error)")
        }
    }
}

/// A fresh idempotency key: `k-` and 32 hexadecimal digits from the system's
/// cryptographic random source.
public func newIdempotencyKey() -> String {
    var rng = SystemRandomNumberGenerator()
    let hex = (0..<16).map { _ in String(format: "%02x", UInt8.random(in: 0...255, using: &rng)) }
    return "k-" + hex.joined()
}

/// The URL sessions a client and its copies share.
final class Transport: Sendable {
    /// Requests and answers, over pooled keep-alive connections.
    let requests: URLSession
    /// Event streams. A stream holds its connection for as long as it is
    /// open, so it never shares the request pool: a request queued behind an
    /// endless answer would wait forever (`integration.md`, rule 5).
    let streams: URLSession

    init(anchors: [SecCertificateBox]?) {
        let delegate = TrustDelegate(anchors: anchors?.map(\.certificate))
        requests = URLSession(configuration: Transport.configuration(), delegate: delegate, delegateQueue: nil)
        let streaming = Transport.configuration()
        // Longer than several of the runtime's 5 s keepalives.
        streaming.timeoutIntervalForRequest = 30
        // The runtime speaks HTTP/1.1, so each open stream holds a connection.
        // URLSession's usual cap (6 a host) would hold a seventh stream back
        // until another ended; the runtime enforces its own limits (8 streams
        // a session).
        streaming.httpMaximumConnectionsPerHost = 1_000
        streams = URLSession(configuration: streaming, delegate: delegate, delegateQueue: nil)
    }

    private static func configuration() -> URLSessionConfiguration {
        let c = URLSessionConfiguration.ephemeral
        c.urlCache = nil
        c.httpCookieStorage = nil
        c.httpShouldSetCookies = false
        c.requestCachePolicy = .reloadIgnoringLocalCacheData
        c.waitsForConnectivity = false
        return c
    }

    deinit {
        requests.finishTasksAndInvalidate()
        streams.finishTasksAndInvalidate()
    }
}

/// A certificate, carried between threads; `SecCertificate` is immutable.
struct SecCertificateBox: @unchecked Sendable {
    let certificate: SecCertificate
}

/// A client of the runtime's API v1, holding one credential.
///
/// The tenant comes from the credential; there is nothing else to set.
public final class RuntimeClient: Sendable {
    public let base: URL
    private let token: String
    private let transport: Transport

    /// A client verifying the server with the system's trust settings.
    public convenience init(base: URL, token: String) {
        self.init(base: base, token: token, transport: Transport(anchors: nil))
    }

    /// A client trusting exactly the CA certificates in `trusting` (PEM): for
    /// a deployment with its own CA, and for tests. Verification, host name
    /// included, stays on.
    public convenience init(base: URL, token: String, trusting pem: Data) throws {
        let anchors = try PEM.certificates(pem).map(SecCertificateBox.init)
        self.init(base: base, token: token, transport: Transport(anchors: anchors))
    }

    private init(base: URL, token: String, transport: Transport) {
        var text = base.absoluteString
        while text.hasSuffix("/") { text.removeLast() }
        self.base = URL(string: text) ?? base
        self.token = token
        self.transport = transport
    }

    /// The same server and trust, another credential.
    public func `as`(token: String) -> RuntimeClient {
        RuntimeClient(base: base, token: token, transport: transport)
    }

    // MARK: - Calls

    /// Call any operation. `ids` fill the path template; a consequential
    /// operation gets a fresh key unless `key` is given. Retry a call that
    /// failed in transport with the same key and the same body.
    public func call(
        _ op: Operation, ids: [String: String] = [:], body: (any Encodable & Sendable)? = nil,
        key: String? = nil, timeoutMs: Int? = nil
    ) async throws -> Answer {
        let spec = op.spec
        var path = spec.path
        for (name, value) in ids {
            guard let v = value.addingPercentEncoding(withAllowedCharacters: .urlPathSegmentAllowed) else {
                throw RuntimeError.notReady("\(op.rawValue): identifier \(name) cannot be sent")
            }
            path = path.replacingOccurrences(of: "{\(name)}", with: v)
        }
        if path.contains("{") {
            throw RuntimeError.notReady("\(op.rawValue): an identifier is missing in \(path)")
        }
        if let t = timeoutMs, t < 1 || t > spec.maxTimeoutMs {
            throw RuntimeError.notReady("\(op.rawValue): timeout must be 1-\(spec.maxTimeoutMs) ms")
        }
        let key: String? =
            switch (key, spec.keyed) {
            case (let k?, _): k
            case (nil, .required): newIdempotencyKey()
            default: nil
            }
        guard let url = URL(string: base.absoluteString + path) else {
            throw RuntimeError.notReady("\(op.rawValue): no address for \(path)")
        }
        var req = URLRequest(url: url)
        req.httpMethod = spec.method
        req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        req.setValue("application/json", forHTTPHeaderField: "Accept")
        if let body {
            req.setValue("application/json", forHTTPHeaderField: "Content-Type")
            do {
                req.httpBody = try JSONEncoder().encode(body)
            } catch {
                throw RuntimeError.notReady("\(op.rawValue): the body could not be encoded: \(error)")
            }
        }
        if let key { req.setValue(key, forHTTPHeaderField: "Idempotency-Key") }
        if let timeoutMs { req.setValue(String(timeoutMs), forHTTPHeaderField: "Syndeo-Timeout-Ms") }
        // URLSession's timeout is between packets; leave the runtime its whole
        // deadline and a margin to answer.
        req.timeoutInterval = Double(timeoutMs ?? spec.timeoutMs) / 1000 + 10

        let data: Data
        let response: URLResponse
        do {
            (data, response) = try await transport.requests.data(for: req)
        } catch {
            throw RuntimeError.transport(String(describing: error))
        }
        guard let http = response as? HTTPURLResponse else {
            throw RuntimeError.unexpected("\(op.rawValue): not an HTTP answer")
        }
        if http.statusCode >= 400 {
            throw Self.apiError(http, data)
        }
        let epoch = http.value(forHTTPHeaderField: "Syndeo-Control-Epoch").flatMap { Epoch($0) }
        return Answer(status: http.statusCode, epoch: epoch, body: data)
    }

    static func apiError(_ http: HTTPURLResponse, _ data: Data) -> RuntimeError {
        guard let wire = try? JSONDecoder().decode(WireError.self, from: data) else {
            let text = String(decoding: data.prefix(200), as: UTF8.self)
            return .unexpected("status \(http.statusCode): \(text)")
        }
        let retryAfter = http.value(forHTTPHeaderField: "Retry-After").flatMap { Double($0) }
        return .api(
            APIError(
                code: wire.code, message: wire.message, retry: wire.retry, detail: wire.detail,
                status: http.statusCode, retryAfter: retryAfter))
    }

    private func s<T: Decodable>(
        _ op: Operation, _ session: SessionID, _ body: (any Encodable & Sendable)? = nil, key: String? = nil
    ) async throws -> T {
        try await call(op, ids: ["session": session], body: body, key: key).decode()
    }

    // MARK: - Runtime and actors

    public func capabilities() async throws -> Capabilities {
        try await call(.capabilities).decode()
    }

    /// A token for an agent or a person, scoped by the application.
    public func issueActorToken(_ req: IssueActorToken) async throws -> ActorToken {
        try await call(.issueActorToken, body: req).decode()
    }

    // MARK: - Sessions

    public func createSession(_ req: CreateSession, key: String? = nil) async throws -> SessionInfo {
        try await call(.createSession, body: req, key: key).decode()
    }

    public func getSession(_ session: SessionID) async throws -> SessionInfo {
        try await s(.getSession, session)
    }

    public func listSessions() async throws -> SessionList {
        try await call(.listSessions).decode()
    }

    public func sessionStatus(_ session: SessionID) async throws -> SessionStatus {
        try await s(.getSessionStatus, session)
    }

    public func deleteSession(_ session: SessionID) async throws -> DeletionReport {
        try await s(.deleteSession, session)
    }

    // MARK: - Pages

    public func navigate(_ session: SessionID, epoch: Epoch, url: String, key: String? = nil) async throws
        -> NavigationResult
    {
        try await s(.navigate, session, NavigateBody(epoch: epoch, url: url), key: key)
    }

    public func pageState(_ session: SessionID) async throws -> PageState {
        try await s(.getPageState, session)
    }

    public func observe(_ session: SessionID) async throws -> Observation {
        try await s(.observePage, session, Empty())
    }

    public func fields(_ session: SessionID) async throws -> FieldList {
        try await s(.inspectFields, session)
    }

    public func text(_ session: SessionID) async throws -> VisibleText {
        try await s(.getVisibleText, session)
    }

    public func find(_ session: SessionID, _ locator: Locator, limit: UInt32 = 20) async throws -> ElementList {
        try await s(.inspectElements, session, FindBody(locator: locator, limit: limit))
    }

    public func readField(_ session: SessionID, element: ElementRef) async throws -> FieldInfo {
        try await s(.readField, session, ElementBody(element: element))
    }

    public func verifyField(_ session: SessionID, element: ElementRef, expected: FieldValue) async throws
        -> FieldVerification
    {
        try await s(.verifyField, session, VerifyBody(element: element, expected: expected))
    }

    // MARK: - Input on the page

    public func typeText(
        _ session: SessionID, epoch: Epoch, element: ElementRef, text: String, replace: Bool = false,
        key: String? = nil
    ) async throws -> ActionResult {
        try await s(.type, session, TypeBody(epoch: epoch, element: element, text: text, replace: replace), key: key)
    }

    public func click(_ session: SessionID, epoch: Epoch, element: ElementRef, key: String? = nil) async throws
        -> ActionResult
    {
        try await s(.click, session, EpochElement(epoch: epoch, element: element), key: key)
    }

    public func check(_ session: SessionID, epoch: Epoch, element: ElementRef, key: String? = nil) async throws
        -> ActionResult
    {
        try await s(.check, session, EpochElement(epoch: epoch, element: element), key: key)
    }

    public func select(
        _ session: SessionID, epoch: Epoch, element: ElementRef, option: OptionChoice, key: String? = nil
    ) async throws -> ActionResult {
        try await s(.select, session, SelectBody(epoch: epoch, element: element, option: option), key: key)
    }

    // MARK: - Control

    public func requestControl(_ session: SessionID, _ req: RequestControl) async throws -> ControlChange {
        try await s(.requestControl, session, req)
    }

    public func transferControl(_ session: SessionID, _ req: TransferControl) async throws -> ControlChange {
        try await s(.transferControl, session, req)
    }

    /// The application gives a paused session to an agent.
    public func assign(_ session: SessionID, to agent: ActorID) async throws -> ControlChange {
        try await transferControl(session, .assign(agent: agent))
    }

    public func releaseControl(_ session: SessionID) async throws -> ControlChange {
        try await s(.releaseControl, session)
    }

    public func pause(_ session: SessionID) async throws -> ControlChange {
        try await s(.pauseExecution, session)
    }

    public func enterPrivate(_ session: SessionID) async throws -> ControlChange {
        try await s(.enterPrivateMode, session)
    }

    public func exitPrivate(_ session: SessionID) async throws -> ControlChange {
        try await s(.exitPrivateMode, session)
    }

    public func allowAgentObservation(_ session: SessionID) async throws -> ControlChange {
        try await s(.allowAgentObservation, session)
    }

    // MARK: - Remote view

    public func startStream(_ session: SessionID, maxFps: UInt8) async throws -> StreamTicket {
        try await s(.startStream, session, StreamBody(maxFps: maxFps))
    }

    /// Pointer input aimed at the frame with `viewportRevision`. `seq` must
    /// rise with each call; the runtime refuses input out of order.
    public func pointer(
        _ session: SessionID, epoch: Epoch, viewportRevision: UInt64, seq: UInt64, events: [PointerEvent]
    ) async throws -> InputAccepted {
        try await s(
            .sendPointerInput, session,
            PointerBody(epoch: epoch, viewportRevision: viewportRevision, seq: seq, events: events))
    }

    public func keyboard(_ session: SessionID, epoch: Epoch, seq: UInt64, events: [KeyEvent]) async throws
        -> InputAccepted
    {
        try await s(.sendKeyboardInput, session, KeyboardBody(epoch: epoch, seq: seq, events: events))
    }

    /// A stream's events, one per server-sent event, on a connection of its
    /// own. Cancelling the consuming task closes it.
    public func events(_ ticket: StreamTicket) -> AsyncThrowingStream<StreamMessage, any Error> {
        events(path: ticket.eventsPath)
    }

    public func events(path: String) -> AsyncThrowingStream<StreamMessage, any Error> {
        let url = URL(string: base.absoluteString + path)
        let token = token
        let streams = transport.streams
        let transport = transport
        return AsyncThrowingStream { continuation in
            let task = Task {
                withExtendedLifetime(transport) {}
                guard let url else {
                    continuation.finish(throwing: RuntimeError.notReady("no address for \(path)"))
                    return
                }
                var req = URLRequest(url: url)
                req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
                req.setValue("text/event-stream", forHTTPHeaderField: "Accept")
                do {
                    let (bytes, response) = try await streams.bytes(for: req)
                    guard let http = response as? HTTPURLResponse else {
                        throw RuntimeError.unexpected("not an HTTP answer")
                    }
                    if http.statusCode >= 400 {
                        var body = Data()
                        for try await b in bytes {
                            body.append(b)
                            if body.count > 65_536 { break }
                        }
                        throw RuntimeClient.apiError(http, body)
                    }
                    var parser = EventParser()
                    var line: [UInt8] = []
                    for try await byte in bytes {
                        if byte != 0x0A {
                            line.append(byte)
                            continue
                        }
                        if line.last == 0x0D { line.removeLast() }
                        if let data = parser.feed(String(decoding: line, as: UTF8.self)) {
                            do {
                                continuation.yield(try JSONDecoder().decode(StreamMessage.self, from: Data(data.utf8)))
                            } catch {
                                throw RuntimeError.unexpected("an event: \(error)")
                            }
                        }
                        line.removeAll(keepingCapacity: true)
                    }
                    continuation.finish()
                } catch let e as RuntimeError {
                    continuation.finish(throwing: e)
                } catch is CancellationError {
                    continuation.finish()
                } catch {
                    continuation.finish(throwing: RuntimeError.transport(String(describing: error)))
                }
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }
}

/// Server-sent events, as the WHATWG specification parses them: `data`
/// lines gather until a blank line dispatches them; comments (`:`) and other
/// fields are skipped.
struct EventParser {
    private var data = ""
    private var any = false

    /// One line, without its end; the event's data when the line ends one.
    mutating func feed(_ line: String) -> String? {
        if line.isEmpty {
            defer {
                data = ""
                any = false
            }
            return any ? data : nil
        }
        if line.hasPrefix(":") { return nil }
        let field: Substring
        var value: Substring
        if let colon = line.firstIndex(of: ":") {
            field = line[..<colon]
            value = line[line.index(after: colon)...]
            if value.hasPrefix(" ") { value = value.dropFirst() }
        } else {
            field = Substring(line)
            value = ""
        }
        if field == "data" {
            if any { data += "\n" }
            data += value
            any = true
        }
        return nil
    }
}

extension CharacterSet {
    static let urlPathSegmentAllowed: CharacterSet = {
        var set = CharacterSet.urlPathAllowed
        set.remove(charactersIn: "/")
        return set
    }()
}

// MARK: - Request bodies without a public type

struct Empty: Encodable, Sendable {}

struct NavigateBody: Encodable, Sendable {
    let epoch: Epoch
    let url: String
}

struct FindBody: Encodable, Sendable {
    let locator: Locator
    let limit: UInt32
}

struct ElementBody: Encodable, Sendable {
    let element: ElementRef
}

struct VerifyBody: Encodable, Sendable {
    let element: ElementRef
    let expected: FieldValue
}

struct TypeBody: Encodable, Sendable {
    let epoch: Epoch
    let element: ElementRef
    let text: String
    let replace: Bool
}

struct EpochElement: Encodable, Sendable {
    let epoch: Epoch
    let element: ElementRef
}

struct SelectBody: Encodable, Sendable {
    let epoch: Epoch
    let element: ElementRef
    let option: OptionChoice
}

struct StreamBody: Encodable, Sendable {
    let maxFps: UInt8
    enum CodingKeys: String, CodingKey { case maxFps = "max_fps" }
}

struct PointerBody: Encodable, Sendable {
    let epoch: Epoch
    let viewportRevision: UInt64
    let seq: UInt64
    let events: [PointerEvent]
    enum CodingKeys: String, CodingKey {
        case epoch, seq, events
        case viewportRevision = "viewport_revision"
    }
}

struct KeyboardBody: Encodable, Sendable {
    let epoch: Epoch
    let seq: UInt64
    let events: [KeyEvent]
}
