import Foundation
import Testing

@testable import SyndeoRuntime

/// The encoded body as a JSON object, for comparison.
private func json(_ value: some Encodable) throws -> NSDictionary {
    let data = try JSONEncoder().encode(value)
    return try #require(JSONSerialization.jsonObject(with: data) as? NSDictionary)
}

private func object(_ text: String) throws -> NSDictionary {
    try #require(JSONSerialization.jsonObject(with: Data(text.utf8)) as? NSDictionary)
}

@Suite("bodies have the shapes the runtime documents")
struct BodyShapes {
    // The same shapes as model.rs's `control_bodies_have_the_documented_shape`
    // and `sensitive_values_have_no_content_field`.
    @Test func controlBodies() throws {
        #expect(try json(RequestControl.take(isPrivate: true)) == object(#"{"action":"take","private":true}"#))
        #expect(try json(TransferControl.accept(epoch: 9)) == object(#"{"action":"accept","epoch":9}"#))
        #expect(try json(TransferControl.assign(agent: "act_a")) == object(#"{"action":"assign","agent":"act_a"}"#))
        #expect(try json(RequestControl.intervention(reason: nil)) == object(#"{"action":"intervention"}"#))
    }

    @Test func aRedactedValueHasNoContent() throws {
        #expect(try json(FieldValue.redacted(length: 8)) == object(#"{"kind":"redacted","value":{"length":8}}"#))
        let back = try JSONDecoder().decode(FieldValue.self, from: Data(#"{"kind":"redacted","value":{"length":8}}"#.utf8))
        #expect(back == .redacted(length: 8))
    }

    @Test func aRoleLocatorIsAPair() throws {
        #expect(try json(Locator.role("textbox", name: nil)) == object(#"{"role":["textbox",null]}"#))
        #expect(try json(Locator.role("textbox", name: "Email")) == object(#"{"role":["textbox","Email"]}"#))
    }

    /// Requests refuse unknown fields, so nothing optional and unset is sent.
    @Test func unsetOptionsAreOmitted() throws {
        #expect(try json(CreateSession(profile: .ephemeral)) == object(#"{"profile":"ephemeral"}"#))
        let token = IssueActorToken(kind: .agent, actor: "act_a", scopes: ["control"], ttlS: 60)
        #expect(try json(token) == object(#"{"kind":"agent","actor":"act_a","scopes":["control"],"ttl_s":60}"#))
    }

    @Test func callersAndUnknownValuesDecode() throws {
        let view = try JSONDecoder().decode(
            ControlView.self,
            from: Data(
                #"{"phase":"a_phase_from_a_newer_runtime","epoch":4,"holder":{"kind":"human","id":"act_p"},"offered_to":null,"private":true,"agent_observation":false}"#
                    .utf8))
        #expect(view.phase.rawValue == "a_phase_from_a_newer_runtime")
        #expect(view.holder == .human("act_p"))
        #expect(view.isPrivate)
    }
}

@Suite("errors and keys")
struct ErrorsAndKeys {
    @Test func anErrorKeepsItsRetryClassAndDetail() throws {
        let http = try #require(
            HTTPURLResponse(
                url: URL(string: "https://127.0.0.1/")!, statusCode: 429, httpVersion: "HTTP/1.1",
                headerFields: ["Retry-After": "3"]))
        let body = Data(
            #"{"code":"rate_limited","message":"slow down","retry":"safe","detail":{"last_seq":12}}"#.utf8)
        guard case .api(let e) = RuntimeClient.apiError(http, body) else {
            Issue.record("not an API error")
            return
        }
        #expect(e.code == .rateLimited)
        #expect(e.retry == .safe)
        #expect(e.retryAfter == 3)
        #expect(e.detail?["last_seq"]?.integerValue == 12)
        #expect(e.status == 429)
    }

    @Test func anUnknownCodeStillDecodes() throws {
        let http = try #require(
            HTTPURLResponse(url: URL(string: "https://127.0.0.1/")!, statusCode: 400, httpVersion: nil, headerFields: nil))
        let e = RuntimeClient.apiError(http, Data(#"{"code":"new_code","message":"m","retry":"never"}"#.utf8))
        #expect(e.code?.rawValue == "new_code")
    }

    @Test func keysHaveTheAcceptedShapeAndDiffer() {
        let a = newIdempotencyKey()
        let b = newIdempotencyKey()
        #expect(a != b)
        // 8-128 of A-Z a-z 0-9 . _ : -
        let allowed = CharacterSet(charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789._:-")
        #expect((8...128).contains(a.count))
        #expect(a.unicodeScalars.allSatisfy(allowed.contains))
    }

    @Test func consequentialOperationsAreMarked() {
        #expect(Operation.createSession.spec.keyed == .required)
        #expect(Operation.navigate.spec.keyed == .required)
        #expect(Operation.getPageState.spec.keyed == .no)
        #expect(Operation.navigate.spec.path == "/v1/sessions/{session}/navigate")
        #expect(ErrorCode.all.contains(.internal))
    }
}

@Suite("server-sent events")
struct ServerSentEvents {
    private func events(_ lines: [String]) -> [String] {
        var p = EventParser()
        return lines.compactMap { p.feed($0) }
    }

    @Test func dataLinesGatherUntilABlankLine() {
        #expect(events(["data: {\"a\":", "data: 1}", ""]) == ["{\"a\":\n1}"])
    }

    @Test func commentsAndOtherFieldsAreSkipped() {
        #expect(events([": keepalive", "", "event: x", "id: 3", "data: d", ""]) == ["d"])
    }

    @Test func aBlankLineWithoutDataDispatchesNothing() {
        #expect(events(["", "", "data:x", ""]) == ["x"])
    }
}
