package com.sum.syndeo.runtime;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sum.syndeo.runtime.Model.Caller;
import com.sum.syndeo.runtime.Model.ControlView;
import com.sum.syndeo.runtime.Model.CreateSession;
import com.sum.syndeo.runtime.Model.FieldValue;
import com.sum.syndeo.runtime.Model.KeyEvent;
import com.sum.syndeo.runtime.Model.Locator;
import com.sum.syndeo.runtime.Model.NetworkPolicy;
import com.sum.syndeo.runtime.Model.PointerEvent;
import com.sum.syndeo.runtime.Model.ProfileKind;
import com.sum.syndeo.runtime.Model.RequestControl;
import com.sum.syndeo.runtime.Model.SessionStatus;
import com.sum.syndeo.runtime.Model.StreamMessage;
import com.sum.syndeo.runtime.Model.TransferControl;
import com.sum.syndeo.runtime.Model.WaitCondition;
import java.net.URI;
import java.net.http.HttpHeaders;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;

/** Bodies, answers, errors and refusals, without a runtime. */
@DisplayName("bodies, answers and errors, without a runtime")
class WireTest {
    private static JsonNode tree(String json) {
        return Json.parse(json.getBytes(StandardCharsets.UTF_8));
    }

    /** A body as the runtime will read it: written, then parsed back. */
    private static JsonNode sent(JsonNode body) {
        return Json.parse(Json.bytes(body));
    }

    private static HttpHeaders headers(Map<String, List<String>> map) {
        return HttpHeaders.of(map, (a, b) -> true);
    }

    /** A client whose every call is refused before any connection is made, or fails to connect. */
    private static final RuntimeClient NOWHERE = RuntimeClient.trusting(
            URI.create("https://127.0.0.1:1"), "sya_unused", Fixtures.SOME_CA.getBytes(StandardCharsets.US_ASCII));

    @Test
    @DisplayName("create_session sends only what is set, with the runtime's names")
    void createSessionBody() {
        CreateSession body = CreateSession.of(ProfileKind.EPHEMERAL)
                .withNetwork(NetworkPolicy.allowing("https://forms.example"))
                .withLabel("a label");
        assertEquals(
                tree("{\"profile\":\"ephemeral\",\"network\":{\"allow_origins\":[\"https://forms.example\"],"
                        + "\"deny_origins\":[],\"downloads\":false},\"label\":\"a label\"}"),
                sent(body.json()));
    }

    @Test
    @DisplayName("control requests are tagged by action")
    void controlBodies() {
        assertEquals(tree("{\"action\":\"take\",\"private\":true}"), sent(Model.json(new RequestControl.Take(true))));
        assertEquals(tree("{\"action\":\"intervention\"}"), sent(Model.json(new RequestControl.Intervention(null))));
        assertEquals(tree("{\"action\":\"acknowledge\"}"), sent(Model.json(new RequestControl.Acknowledge())));
        assertEquals(
                tree("{\"action\":\"assign\",\"agent\":\"act_a\"}"),
                sent(Model.json(new TransferControl.Assign("act_a"))));
        assertEquals(tree("{\"action\":\"accept\",\"epoch\":7}"), sent(Model.json(new TransferControl.Accept(7))));
        assertEquals(tree("{\"action\":\"reconnect\"}"), sent(Model.json(new TransferControl.Reconnect())));
    }

    @Test
    @DisplayName("locators, field values, conditions and input have the runtime's shapes")
    void sumTypes() {
        assertEquals(tree("{\"role\":[\"button\",null]}"), sent(Model.json(new Locator.Role("button", null))));
        assertEquals(tree("{\"role\":[\"button\",\"Submit\"]}"), sent(Model.json(new Locator.Role("button", "Submit"))));
        assertEquals(tree("{\"label\":\"Email\"}"), sent(Model.json(new Locator.Label("Email"))));
        assertEquals(
                tree("{\"kind\":\"redacted\",\"value\":{\"length\":8}}"),
                sent(Model.json(new FieldValue.Redacted(8))));
        assertEquals(
                tree("{\"kind\":\"selected\",\"value\":[\"pro\"]}"),
                sent(Model.json(new FieldValue.Selected(List.of("pro")))));
        assertEquals(
                tree("{\"until\":\"element_gone\",\"locator\":{\"css\":\"#spinner\"}}"),
                sent(Model.json(new WaitCondition.ElementGone(new Locator.Css("#spinner")))));
        assertEquals(
                tree("{\"until\":\"text\",\"contains\":\"Thanks\"}"),
                sent(Model.json(new WaitCondition.TextContains("Thanks"))));
        assertEquals(
                tree("{\"kind\":\"compose\",\"text\":\"ka\",\"selection_start\":0,\"selection_end\":2}"),
                sent(Model.json(new KeyEvent.Compose("ka", 0, 2))));
        assertEquals(
                tree("{\"kind\":\"move\",\"x\":320.5,\"y\":200.0,\"button\":\"none\",\"click_count\":0,"
                        + "\"delta_x\":0.0,\"delta_y\":0.0,\"modifiers\":0}"),
                sent(PointerEvent.move(320.5, 200).json()));
    }

    @Test
    @DisplayName("answers decode; kinds and phases this client does not know still decode")
    void answers() {
        ControlView v = ControlView.read(tree(
                "{\"phase\":\"something_new\",\"epoch\":12,\"holder\":{\"kind\":\"robot\"},"
                        + "\"offered_to\":null,\"private\":false,\"agent_observation\":true,\"added_later\":1}"));
        assertEquals("something_new", v.phase().value());
        assertEquals(12, v.epoch());
        assertEquals(new Caller.Other("robot"), v.holder());
        assertNull(v.offeredTo());

        ControlView held = ControlView.read(tree(
                "{\"phase\":\"agent_controlled\",\"epoch\":3,\"holder\":{\"kind\":\"agent\",\"id\":\"act_a\"},"
                        + "\"private\":false,\"agent_observation\":true}"));
        assertEquals(Model.Phase.AGENT_CONTROLLED, held.phase());
        assertEquals(new Caller.Agent("act_a"), held.holder());

        SessionStatus older = SessionStatus.read(tree(
                "{\"session\":\"ses_1\",\"lifecycle\":\"running\",\"control\":{\"phase\":\"paused\",\"epoch\":1,"
                        + "\"holder\":null,\"private\":false,\"agent_observation\":true},"
                        + "\"browser_alive\":true,\"restarts\":0}"));
        assertTrue(older.stateDurable(), "a runtime that does not say is durable");

        assertThrows(Json.Bad.class, () -> ControlView.read(tree("{\"phase\":\"paused\"}")));
        assertThrows(Json.Bad.class, () -> ControlView.read(tree(
                "{\"phase\":\"paused\",\"epoch\":-1,\"private\":false,\"agent_observation\":true}")));
    }

    @Test
    @DisplayName("stream events decode, frames with their image")
    void streamEvents() {
        StreamMessage f = Model.streamMessage(tree(
                "{\"type\":\"frame\",\"seq\":4,\"viewport_revision\":2,\"width\":640,\"height\":400,"
                        + "\"format\":\"png\",\"data\":\"iVBORw0KGgo=\"}"));
        StreamMessage.FrameMessage frame = assertInstanceOf(StreamMessage.FrameMessage.class, f);
        assertEquals(2, frame.frame().viewportRevision());
        assertArrayEquals(
                new byte[] {(byte) 0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A},
                frame.frame().image().orElseThrow());
        assertInstanceOf(StreamMessage.Ended.class, Model.streamMessage(tree("{\"type\":\"ended\"}")));
        assertEquals(
                new StreamMessage.Revoked("private mode"),
                Model.streamMessage(tree("{\"type\":\"revoked\",\"reason\":\"private mode\"}")));
        assertEquals(new StreamMessage.Other("audio"), Model.streamMessage(tree("{\"type\":\"audio\"}")));
    }

    @Test
    @DisplayName("an error carries code, retry rule, detail and Retry-After; an unknown code survives")
    void errors() {
        SyndeoException e = RuntimeClient.apiError(
                Operation.TYPE,
                409,
                headers(Map.of("Retry-After", List.of("3"))),
                ("{\"code\":\"stale_epoch\",\"message\":\"control changed\",\"retry\":\"after_change\","
                                + "\"detail\":{\"epoch\":7,\"by\":{\"kind\":\"human\"}}}")
                        .getBytes(StandardCharsets.UTF_8));
        ApiException api = assertInstanceOf(ApiException.class, e);
        assertEquals(ErrorCode.STALE_EPOCH, api.code());
        assertEquals(Retry.AFTER_CHANGE, api.retry());
        assertEquals(409, api.status());
        assertEquals(7, api.detailLong("epoch").orElseThrow());
        assertEquals(Duration.ofSeconds(3), api.retryAfter().orElseThrow());
        assertEquals(Map.of("kind", "human"), ((Map<?, ?>) api.detail()).get("by"));

        ApiException newer = assertInstanceOf(ApiException.class, RuntimeClient.apiError(
                Operation.TYPE, 500, headers(Map.of()),
                "{\"code\":\"brand_new\",\"message\":\"m\",\"retry\":\"reconcile\"}".getBytes(StandardCharsets.UTF_8)));
        assertEquals("brand_new", newer.code().value());
        assertEquals(Retry.RECONCILE, newer.retry());
        assertTrue(newer.retryAfter().isEmpty());

        assertInstanceOf(UnexpectedAnswerException.class, RuntimeClient.apiError(
                Operation.TYPE, 502, headers(Map.of()), "<html>bad gateway</html>".getBytes(StandardCharsets.UTF_8)));
    }

    @Test
    @DisplayName("idempotency keys are fresh, and of the form the runtime accepts")
    void keys() {
        String a = RuntimeClient.newIdempotencyKey();
        String b = RuntimeClient.newIdempotencyKey();
        assertTrue(a.matches("k-[0-9a-f]{32}"), a);
        assertNotEquals(a, b);
    }

    @Test
    @DisplayName("the tables are the server's")
    void tables() {
        assertEquals(Keyed.REQUIRED, Operation.CREATE_SESSION.keyed());
        assertEquals(IfNoAnswer.SAME_KEY, Operation.CREATE_SESSION.ifNoAnswer());
        assertEquals(IfNoAnswer.CHECK_STATE, Operation.REQUEST_CONTROL.ifNoAnswer());
        assertEquals(IfNoAnswer.SAFE, Operation.OBSERVE_PAGE.ifNoAnswer());
        assertEquals("/v1/sessions/{session}/streams/{stream}/events", Operation.STREAM_EVENTS.path());
        assertEquals(26, ErrorCode.ALL.size());
        assertTrue(ErrorCode.ALL.contains(new ErrorCode("not_found")));
    }

    @Test
    @DisplayName("identifiers are one path segment each")
    void segments() {
        assertEquals("ses_1", RuntimeClient.segment("ses_1"));
        assertEquals("a%20b%2F..%3F%C3%BC", RuntimeClient.segment("a b/..?ü"));
    }

    @Test
    @DisplayName("a call the API would refuse is not sent")
    void refusedBeforeSending() {
        assertThrows(NotSentException.class, () -> NOWHERE.call(Operation.GET_SESSION, Map.of()));
        assertThrows(NotSentException.class, () -> NOWHERE.call(Operation.GET_SESSION, Map.of("session", "")));
        assertThrows(NotSentException.class, () -> NOWHERE.call(Operation.GET_SESSION, Map.of("session", "s", "tab", "t")));
        assertThrows(NotSentException.class,
                () -> NOWHERE.call(Operation.GET_SESSION, Map.of("session", "s"), null, null, 0));
        assertThrows(NotSentException.class,
                () -> NOWHERE.call(Operation.GET_SESSION, Map.of("session", "s"), null, null, 60_001));
        assertThrows(NotSentException.class,
                () -> NOWHERE.call(Operation.GET_SESSION, Map.of("session", "s"), null, "k-0123456789", null));
        assertThrows(NotSentException.class,
                () -> NOWHERE.call(Operation.CREATE_SESSION, null, "{}", "short", null));
        assertThrows(NotSentException.class, () -> NOWHERE.events("https://elsewhere.example/v1/x"));
        assertThrows(NotSentException.class, () -> NOWHERE.events("/v1/../admin"));
        assertTrue(NOWHERE.callAsync(Operation.GET_SESSION, Map.of(), null, null, null).isCompletedExceptionally());
    }

    @Test
    @DisplayName("only https, and only a token without spaces")
    void construction() {
        byte[] ca = Fixtures.SOME_CA.getBytes(StandardCharsets.US_ASCII);
        assertThrows(IllegalArgumentException.class,
                () -> RuntimeClient.trusting(URI.create("http://127.0.0.1:1"), "t", ca));
        assertThrows(IllegalArgumentException.class,
                () -> RuntimeClient.trusting(URI.create("https://u:p@127.0.0.1:1"), "t", ca));
        assertThrows(IllegalArgumentException.class,
                () -> RuntimeClient.trusting(URI.create("https://127.0.0.1:1"), "a token", ca));
        assertThrows(IllegalArgumentException.class,
                () -> RuntimeClient.trusting(URI.create("https://127.0.0.1:1"), "t", "not PEM".getBytes(StandardCharsets.US_ASCII)));
        assertEquals("https://127.0.0.1:1", RuntimeClient.trusting(URI.create("https://127.0.0.1:1//"), "t", ca).base().toString());
        assertFalse(NOWHERE.toString().contains("sya_unused"), "the credential is not shown");
    }

    @Test
    @DisplayName("no answer: a consequential call says which key to send again with")
    void noAnswer() {
        TransportException safe = assertThrows(TransportException.class, NOWHERE::capabilities);
        assertEquals(IfNoAnswer.SAFE, safe.ifNoAnswer());
        assertTrue(safe.idempotencyKey().isEmpty());
        assertFalse(safe.timedOut());
        assertFalse(safe.cancelled());

        TransportException keyed = assertThrows(
                TransportException.class, () -> NOWHERE.createSession(CreateSession.of(ProfileKind.EPHEMERAL), "k-the-same-key"));
        assertEquals(IfNoAnswer.SAME_KEY, keyed.ifNoAnswer());
        assertEquals("k-the-same-key", keyed.idempotencyKey().orElseThrow());
        assertEquals(Operation.CREATE_SESSION, keyed.operation().orElseThrow());
    }
}
