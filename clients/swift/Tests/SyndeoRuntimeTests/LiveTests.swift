import Foundation
import Testing

import SyndeoRuntime

// Against a running runtime with the mock engine. The Rust test
// `crates/syndeo-runtime/tests/swift_client.rs` starts one, sets these
// variables, runs this package's tests, and fails if any was skipped:
//
//   SYNDEO_TEST_BASE      https://127.0.0.1:<port>
//   SYNDEO_TEST_CA        the CA that issued the runtime's certificate (PEM)
//   SYNDEO_TEST_OTHER_CA  a CA that did not (PEM)
//   SYNDEO_TEST_APP_A     tenant A's application token
//   SYNDEO_TEST_APP_B     tenant B's application token
//
// Nothing here is a browser: the mock's frames are labelled test cards.

struct Live {
    let base: URL
    let ca: Data
    let otherCA: Data
    let appA: RuntimeClient
    let appB: RuntimeClient

    static var configured: Bool { ProcessInfo.processInfo.environment["SYNDEO_TEST_BASE"] != nil }

    init() throws {
        let env = ProcessInfo.processInfo.environment
        base = try #require(env["SYNDEO_TEST_BASE"].flatMap(URL.init(string:)))
        ca = try Data(contentsOf: URL(fileURLWithPath: try #require(env["SYNDEO_TEST_CA"])))
        otherCA = try Data(contentsOf: URL(fileURLWithPath: try #require(env["SYNDEO_TEST_OTHER_CA"])))
        appA = try RuntimeClient(base: base, token: try #require(env["SYNDEO_TEST_APP_A"]), trusting: ca)
        appB = try RuntimeClient(base: base, token: try #require(env["SYNDEO_TEST_APP_B"]), trusting: ca)
    }

    static let agentScopes = [
        "sessions:read", "browser:navigate", "browser:observe", "browser:interact", "media:view", "control",
    ]

    func session(_ label: String = "swift client test") async throws -> SessionInfo {
        try await appA.createSession(
            CreateSession(
                profile: .ephemeral, network: NetworkPolicy(allowOrigins: ["https://forms.example"]), label: label))
    }

    func actor(_ kind: ActorKind, _ id: ActorID, _ session: SessionID) async throws -> RuntimeClient {
        let t = try await appA.issueActorToken(
            IssueActorToken(kind: kind, actor: id, scopes: Live.agentScopes, sessions: [session], ttlS: 600))
        return appA.as(token: t.token)
    }
}

/// The error code a call failed with; a success is recorded as a failure.
func code<T>(_ call: () async throws -> T, sourceLocation: SourceLocation = #_sourceLocation) async -> ErrorCode? {
    do {
        let v = try await call()
        Issue.record("expected an error, got \(v)", sourceLocation: sourceLocation)
        return nil
    } catch let RuntimeError.api(e) {
        return e.code
    } catch {
        Issue.record("not an API error: \(error)", sourceLocation: sourceLocation)
        return nil
    }
}

/// The next event matching `want`, within `seconds`.
func next(
    _ events: inout AsyncThrowingStream<StreamMessage, any Error>.AsyncIterator, within seconds: Double,
    _ want: (StreamMessage) -> Bool
) async throws -> StreamMessage? {
    let deadline = Date().addingTimeInterval(seconds)
    while Date() < deadline {
        guard let ev = try await events.next() else { return nil }
        if want(ev) { return ev }
    }
    return nil
}

/// `body`'s result, or nil if it takes longer than `seconds`.
func within<T: Sendable>(_ seconds: Double, _ body: @escaping @Sendable () async throws -> T) async throws -> T? {
    try await withThrowingTaskGroup(of: T?.self) { group in
        group.addTask { try await body() }
        group.addTask {
            try await Task.sleep(nanoseconds: UInt64(seconds * 1_000_000_000))
            return nil
        }
        let first = try await group.next() ?? nil
        group.cancelAll()
        return first
    }
}

@Suite("against the runtime", .enabled(if: Live.configured), .serialized)
struct AgainstTheRuntime {
    @Test("the mock says it is the mock, and unsandboxed")
    func theMockIsNamed() async throws {
        let live = try Live()
        let caps = try await live.appA.capabilities()
        #expect(caps.engine.name == "mock")
        #expect(caps.engine.sandboxed == false)
        #expect(caps.apiVersions.contains { $0.major == 1 })
    }

    @Test("a server whose certificate another CA issued is refused, and so is one the system does not trust")
    func otherAuthoritiesAreRefused() async throws {
        let live = try Live()
        let pinnedElsewhere = try RuntimeClient(base: live.base, token: "sya_unused", trusting: live.otherCA)
        let system = RuntimeClient(base: live.base, token: "sya_unused")
        for client in [pinnedElsewhere, system] {
            do {
                _ = try await client.capabilities()
                Issue.record("an untrusted server was answered")
            } catch RuntimeError.transport {
                // No answer was read.
            } catch {
                Issue.record("expected a transport failure, got \(error)")
            }
        }
    }

    @Test("a name the server's certificate does not carry is refused, though its CA is trusted")
    func theHostNameIsChecked() async throws {
        let live = try Live()
        var parts = try #require(URLComponents(url: live.base, resolvingAgainstBaseURL: false))
        parts.host = "localhost"
        let byName = try RuntimeClient(base: try #require(parts.url), token: "sya_unused", trusting: live.ca)
        do {
            _ = try await byName.capabilities()
            Issue.record("a certificate for 127.0.0.1 was accepted for localhost")
        } catch RuntimeError.transport(let why) {
            // The connection was made (the runtime listens on 127.0.0.1) and
            // refused at the certificate, not before.
            #expect(!why.contains("Code=-1004"), "could not connect at all: \(why)")
        } catch {
            Issue.record("expected a transport failure, got \(error)")
        }
    }

    @Test("one key creates one session; another tenant cannot see or delete it")
    func sessionsAreKeyedAndTenantBound() async throws {
        let live = try Live()
        let key = newIdempotencyKey()
        let body = CreateSession(profile: .ephemeral, label: "keyed")
        let first = try await live.appA.createSession(body, key: key)
        let again = try await live.appA.createSession(body, key: key)
        #expect(again.id == first.id, "the stored result, not a second session")
        #expect(try await live.appA.listSessions().sessions.filter { $0.label == "keyed" }.count == 1)
        let changed = CreateSession(profile: .ephemeral, label: "keyed, but a different body")
        #expect(await code { try await live.appA.createSession(changed, key: key) } == .idempotencyKeyReused)

        #expect(await code { try await live.appB.getSession(first.id) } == .notFound)
        #expect(await code { try await live.appB.deleteSession(first.id) } == .notFound)
        #expect(try await live.appB.listSessions().sessions.allSatisfy { $0.id != first.id })

        let report = try await live.appA.deleteSession(first.id)
        #expect(report.session == first.id)
        #expect(report.profileRemoved)
        #expect(await code { try await live.appA.getSession(first.id) } == .notFound)
    }

    @Test("an agent acts at its epoch, and a person's takeover fences it")
    func takeoverFencesTheAgent() async throws {
        let live = try Live()
        let s = try await live.session().id
        let agent = try await live.actor(.agent, "act_swiftagent", s)
        let person = try await live.actor(.human, "act_swiftperson", s)

        let e0 = try await live.appA.getSession(s).control.epoch
        #expect(await code { try await agent.navigate(s, epoch: e0, url: "https://forms.example/form") } == .notController)
        let assigned = try await live.appA.assign(s, to: "act_swiftagent")
        #expect(assigned.control.phase == .agentControlled)
        let epoch = assigned.control.epoch

        _ = try await agent.navigate(s, epoch: epoch, url: "https://forms.example/form")
        let name = try #require(try await agent.fields(s).fields.first { $0.label == "Full name" })
        _ = try await agent.typeText(s, epoch: epoch, element: name.element, text: "Ada Lovelace")
        #expect(try await agent.readField(s, element: name.element).value == .text("Ada Lovelace"))
        #expect(try await agent.verifyField(s, element: name.element, expected: .text("Ada Lovelace")).matches)

        let taken = try await person.requestControl(s, .take(isPrivate: false))
        #expect(taken.control.phase == .humanControlled)
        #expect(taken.control.epoch > epoch)
        #expect(taken.by == .human("act_swiftperson"))
        #expect(await code { try await agent.typeText(s, epoch: epoch, element: name.element, text: "x") } == .staleEpoch)
        #expect(
            await code { try await agent.typeText(s, epoch: taken.control.epoch, element: name.element, text: "x") }
                == .notController)
        #expect(await code { try await live.appA.assign(s, to: "act_swiftagent") } == .controlConflict)

        // Every answer about the session carries the epoch.
        let answer = try await agent.call(.getPageState, ids: ["session": s])
        #expect(answer.epoch == taken.control.epoch)
        _ = try await live.appA.deleteSession(s)
    }

    @Test("in private mode the agent and the application see nothing, and the person still does")
    func privateModeWithholdsThePage() async throws {
        let live = try Live()
        let s = try await live.session().id
        let agent = try await live.actor(.agent, "act_swiftagent2", s)
        let person = try await live.actor(.human, "act_swiftperson2", s)
        let epoch = try await live.appA.assign(s, to: "act_swiftagent2").control.epoch
        _ = try await agent.navigate(s, epoch: epoch, url: "https://forms.example/form")

        let taken = try await person.requestControl(s, .take(isPrivate: true))
        #expect(taken.control.isPrivate)
        #expect(await code { try await agent.observe(s) } == .observationRevoked)
        #expect(await code { try await agent.text(s) } == .observationRevoked)
        #expect(await code { try await live.appA.observe(s) } == .observationRevoked)
        #expect(try await person.pageState(s).origin == "https://forms.example")
        _ = try await live.appA.deleteSession(s)
    }

    @Test("a person's stream shows labelled test cards and control changes, and requests go on meanwhile")
    func aStreamOfItsOwn() async throws {
        let live = try Live()
        let s = try await live.session().id
        let person = try await live.actor(.human, "act_swiftviewer", s)
        let ticket = try await person.startStream(s, maxFps: 10)
        var events = person.events(ticket).makeAsyncIterator()

        // Seven more, the most a session has: each holds a connection, and
        // none waits for another to end.
        var others: [StreamTicket] = []
        for _ in 0..<7 { others.append(try await person.startStream(s, maxFps: 2)) }
        let (opened, framed) = AsyncStream<Void>.makeStream()
        let holders = others.map { t in
            Task {
                var it = person.events(t).makeAsyncIterator()
                if try await next(&it, within: 10, { if case .frame = $0 { true } else { false } }) != nil {
                    framed.yield()
                }
                while try await it.next() != nil {}
            }
        }
        defer { holders.forEach { $0.cancel() } }
        let count = others.count
        let all = try await within(15) {
            var n = 0
            for await _ in opened {
                n += 1
                if n == count { break }
            }
            return n
        }
        #expect(all == count, "every stream showed a frame while the others stayed open")

        let first = try await next(&events, within: 10) { if case .frame = $0 { true } else { false } }
        guard case .frame(let frame)? = first else {
            Issue.record("no frame")
            return
        }
        #expect(frame.format == .png)
        #expect(frame.width == 640 && frame.height == 400)
        let png = try #require(frame.image)
        #expect(png.prefix(8) == Data([0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]))

        // While eight streams hold connections, other calls are not queued
        // behind them (integration.md, rule 5).
        let answered = try await within(10) {
            try await withThrowingTaskGroup(of: SessionInfo.self) { group in
                for _ in 0..<20 { group.addTask { try await person.getSession(s) } }
                var n = 0
                for try await info in group where info.id == s { n += 1 }
                return n
            }
        }
        #expect(answered == 20, "requests answered while the streams were open")

        // The person takes over; the stream says so.
        let taken = try await person.requestControl(s, .take(isPrivate: false))
        let control = try await next(&events, within: 10) {
            if case .control(let v) = $0 { v.epoch == taken.control.epoch } else { false }
        }
        guard case .control(let view)? = control else {
            Issue.record("no control event for epoch \(taken.control.epoch)")
            return
        }
        #expect(view.phase == .humanControlled)

        // The person's pointer reaches the engine and shows in a later frame.
        let accepted = try await person.pointer(
            s, epoch: taken.control.epoch, viewportRevision: frame.viewportRevision, seq: 1,
            events: [PointerEvent(kind: .move, x: 320, y: 200)])
        #expect(accepted.seq == 1)
        let moved = try await next(&events, within: 10) {
            if case .frame(let f) = $0 { f.data != frame.data } else { false }
        }
        #expect(moved != nil, "a frame drawn after the pointer moved")

        // Input out of order is refused.
        #expect(
            await code {
                try await person.pointer(
                    s, epoch: taken.control.epoch, viewportRevision: frame.viewportRevision, seq: 1,
                    events: [PointerEvent(kind: .move, x: 10, y: 10)])
            } != nil)
        _ = try await live.appA.deleteSession(s)
    }
}
