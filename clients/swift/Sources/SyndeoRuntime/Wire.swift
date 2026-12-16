import Foundation

/// Whether an operation takes an `Idempotency-Key`.
public enum Keyed: Sendable {
    /// No side effects; no key.
    case no
    /// A key is accepted and honoured.
    case optional
    /// Consequential: refused without a key. The client sends a fresh one
    /// unless given one.
    case required
}

/// How an operation is called. Generated from the server's table
/// (`Generated.swift`).
public struct OperationSpec: Sendable, Equatable {
    public let method: String
    /// The path template; `{session}`, `{tab}` and `{stream}` are identifiers.
    public let path: String
    public let keyed: Keyed
    public let timeoutMs: Int
    public let maxTimeoutMs: Int
}

/// An error code. Codes this client does not know still decode, so a newer
/// runtime's errors reach the caller intact.
public struct ErrorCode: RawRepresentable, Hashable, Codable, Sendable, CustomStringConvertible {
    public let rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public var description: String { rawValue }
}

/// What to do about an error: never decide by status code alone.
public struct Retry: RawRepresentable, Hashable, Codable, Sendable, CustomStringConvertible {
    public let rawValue: String
    public init(rawValue: String) { self.rawValue = rawValue }
    public var description: String { rawValue }

    /// Retry the same request.
    public static let safe = Retry(rawValue: "safe")
    /// Retry only after the condition changes, for example after re-reading
    /// the page.
    public static let afterChange = Retry(rawValue: "after_change")
    /// The outcome is unknown: inspect state before acting again.
    public static let reconcile = Retry(rawValue: "reconcile")
    /// The request is wrong.
    public static let never = Retry(rawValue: "never")
}

/// Any JSON value, for `detail` and for operations without a typed helper.
public enum JSONValue: Codable, Sendable, Equatable {
    case null
    case bool(Bool)
    case integer(Int64)
    case number(Double)
    case string(String)
    case array([JSONValue])
    case object([String: JSONValue])

    public init(from decoder: any Decoder) throws {
        let c = try decoder.singleValueContainer()
        if c.decodeNil() {
            self = .null
        } else if let b = try? c.decode(Bool.self) {
            self = .bool(b)
        } else if let i = try? c.decode(Int64.self) {
            self = .integer(i)
        } else if let d = try? c.decode(Double.self) {
            self = .number(d)
        } else if let s = try? c.decode(String.self) {
            self = .string(s)
        } else if let a = try? c.decode([JSONValue].self) {
            self = .array(a)
        } else {
            self = .object(try c.decode([String: JSONValue].self))
        }
    }

    public func encode(to encoder: any Encoder) throws {
        var c = encoder.singleValueContainer()
        switch self {
        case .null: try c.encodeNil()
        case .bool(let b): try c.encode(b)
        case .integer(let i): try c.encode(i)
        case .number(let d): try c.encode(d)
        case .string(let s): try c.encode(s)
        case .array(let a): try c.encode(a)
        case .object(let o): try c.encode(o)
        }
    }

    public subscript(key: String) -> JSONValue? {
        if case .object(let o) = self { return o[key] }
        return nil
    }

    public var integerValue: Int64? {
        if case .integer(let i) = self { return i }
        return nil
    }

    public var stringValue: String? {
        if case .string(let s) = self { return s }
        return nil
    }
}

/// An error as the runtime returns it. `message` is for people.
public struct APIError: Error, Sendable, Equatable, CustomStringConvertible {
    public let code: ErrorCode
    public let message: String
    public let retry: Retry
    /// Structured detail (current epoch, last sequence number, the missing
    /// capability). Never secrets.
    public let detail: JSONValue?
    /// The HTTP status it came with.
    public let status: Int
    /// `Retry-After`, in seconds, when the runtime sent one.
    public let retryAfter: Double?

    public var description: String { "\(code): \(message)" }
}

struct WireError: Decodable {
    let code: ErrorCode
    let message: String
    let retry: Retry
    let detail: JSONValue?
}

/// Why a call failed.
public enum RuntimeError: Error, Sendable, CustomStringConvertible {
    /// The runtime answered with an error.
    case api(APIError)
    /// No answer: the request may or may not have arrived. A consequential
    /// operation may be retried with the same idempotency key and body.
    case transport(String)
    /// An answer this client could not read.
    case unexpected(String)
    /// Nothing was sent: the client lacks what the request needs.
    case notReady(String)

    /// The runtime's error code, if the runtime answered.
    public var code: ErrorCode? {
        if case .api(let e) = self { return e.code }
        return nil
    }

    public var description: String {
        switch self {
        case .api(let e): "\(e)"
        case .transport(let why): "transport: \(why)"
        case .unexpected(let why): "unexpected answer: \(why)"
        case .notReady(let why): "not ready: \(why)"
        }
    }
}
