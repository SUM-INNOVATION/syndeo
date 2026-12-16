package com.sum.syndeo.runtime;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sum.syndeo.runtime.Model.StreamMessage;
import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.io.PipedInputStream;
import java.io.PipedOutputStream;
import java.net.ConnectException;
import java.net.http.HttpHeaders;
import java.net.http.HttpTimeoutException;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

/** Server-sent events and the stream reader, fed from a pipe rather than a runtime. */
@DisplayName("event streams, without a runtime")
class StreamTest {
    private static final HttpHeaders SSE =
            HttpHeaders.of(Map.of("Content-Type", List.of("text/event-stream")), (a, b) -> true);

    private static String control(long epoch) {
        return "data: {\"type\":\"control\",\"control\":{\"phase\":\"paused\",\"epoch\":" + epoch
                + ",\"holder\":null,\"private\":false,\"agent_observation\":true}}\n\n";
    }

    private static String frame(long seq) {
        return "data: {\"type\":\"frame\",\"seq\":" + seq + ",\"viewport_revision\":1,\"width\":640,"
                + "\"height\":400,\"format\":\"png\",\"data\":\"iVBORw0KGgo=\"}\n\n";
    }

    private static void write(OutputStream out, String s) throws IOException {
        out.write(s.getBytes(StandardCharsets.UTF_8));
        out.flush();
    }

    private static List<String> lines(String text, int limit) throws IOException {
        LineReader r = new LineReader(new ByteArrayInputStream(text.getBytes(StandardCharsets.UTF_8)), limit);
        List<String> out = new ArrayList<>();
        String line;
        while ((line = r.next()) != null) {
            out.add(line);
        }
        return out;
    }

    /** A stream over a pipe this test writes to. */
    private static final class Piped implements AutoCloseable {
        final PipedOutputStream out = new PipedOutputStream();
        final CompletableFuture<Void> exchange = new CompletableFuture<>();
        final EventStream stream;

        Piped(int status, HttpHeaders headers, Duration idle) throws IOException {
            PipedInputStream in = new PipedInputStream(out, 1 << 16);
            stream = EventStream.start(
                    CompletableFuture.completedFuture(new EventStream.Opened(status, headers, in)), exchange, idle);
        }

        @Override
        public void close() {
            stream.close();
        }
    }

    private static void awaitFinished(EventStream s) throws InterruptedException {
        long deadline = System.nanoTime() + Duration.ofSeconds(10).toNanos();
        while (!s.isFinished() && System.nanoTime() < deadline) {
            Thread.sleep(10);
        }
        assertTrue(s.isFinished(), "the stream did not finish");
    }

    @Test
    @DisplayName("lines end at CR LF, LF or CR; a leading BOM goes; a partial last line is dropped")
    void lineEnds() throws IOException {
        assertEquals(List.of("a", "b", "c", "", "d"), lines("\uFEFFa\r\nb\nc\r\rd\nunfinished", 1024));
        assertEquals(List.of("x\uFEFF"), lines("x\uFEFF\n", 1024));
        assertThrows(IOException.class, () -> lines("0123456789\n", 4));
    }

    @Test
    @DisplayName("data lines gather until a blank line; comments and other fields are skipped")
    void events() {
        EventParser p = new EventParser();
        assertNull(p.feed(": keepalive"));
        assertNull(p.feed(""));
        assertNull(p.feed("event: frame"));
        assertNull(p.feed("data: one"));
        assertNull(p.feed("data:two"));
        assertNull(p.feed("data"));
        assertNull(p.feed("id: 7"));
        assertEquals("one\ntwo\n", p.feed(""));
        assertNull(p.feed(""));
        assertNull(p.feed("data:  spaced"));
        assertEquals(" spaced", p.feed(""));
    }

    @Test
    @DisplayName("a reader that falls behind gets the newest frames; control and end are never dropped")
    void latestWins() throws Exception {
        try (Piped p = new Piped(200, SSE, Duration.ofSeconds(30))) {
            write(p.out, ": keepalive\n\n" + control(1));
            for (int i = 1; i <= 20; i++) {
                write(p.out, frame(i));
            }
            write(p.out, control(2) + "data: {\"type\":\"ended\"}\n\n");
            p.out.close();
            awaitFinished(p.stream);

            List<StreamMessage> got = new ArrayList<>();
            Optional<StreamMessage> m;
            while ((m = p.stream.next(Duration.ofMillis(10))).isPresent()) {
                got.add(m.get());
            }
            assertEquals(2 + EventStream.FRAMES_KEPT + 1, got.size(), got.toString());
            assertEquals(1, assertInstanceOf(StreamMessage.ControlMessage.class, got.get(0)).control().epoch());
            for (int i = 0; i < EventStream.FRAMES_KEPT; i++) {
                StreamMessage.FrameMessage f = assertInstanceOf(StreamMessage.FrameMessage.class, got.get(1 + i));
                assertEquals(20 - EventStream.FRAMES_KEPT + 1 + i, f.frame().seq());
            }
            assertEquals(2, assertInstanceOf(StreamMessage.ControlMessage.class, got.get(9)).control().epoch());
            assertInstanceOf(StreamMessage.Ended.class, got.get(10));
        }
    }

    @Test
    @DisplayName("keepalives hold a stream open; silence past the limit fails it")
    void idle() throws Exception {
        try (Piped p = new Piped(200, SSE, Duration.ofMillis(800))) {
            for (int i = 0; i < 12; i++) {
                write(p.out, ": keepalive\n");
                Thread.sleep(150);
            }
            assertTrue(p.stream.next(Duration.ofMillis(1)).isEmpty());
            long start = System.nanoTime();
            TransportException e = assertThrows(TransportException.class, () -> p.stream.next(Duration.ofSeconds(10)));
            assertTrue(e.timedOut());
            assertTrue(e.operation().isEmpty());
            assertTrue(System.nanoTime() - start < Duration.ofSeconds(5).toNanos(), "failed promptly");
            assertTrue(p.exchange.isCancelled(), "the exchange was let go");
            assertThrows(IOException.class, () -> write(p.out, ": keepalive\n"), "the connection was closed");
        }
    }

    @Test
    @DisplayName("close lets go of the connection, and the stream reads as finished")
    void close() throws Exception {
        Piped p = new Piped(200, SSE, Duration.ofSeconds(30));
        write(p.out, control(1));
        assertInstanceOf(StreamMessage.ControlMessage.class, p.stream.next(Duration.ofSeconds(10)).orElseThrow());
        p.stream.close();
        assertTrue(p.stream.isFinished());
        assertTrue(p.stream.next(Duration.ofSeconds(1)).isEmpty(), "no failure for a stream closed on purpose");
        assertTrue(p.exchange.isCancelled());
        assertThrows(IOException.class, () -> write(p.out, frame(1)), "the connection was closed");
    }

    @Test
    @DisplayName("a refused stream throws the runtime's error; a wrong content type is unexpected")
    void refused() throws Exception {
        PipedOutputStream out = new PipedOutputStream();
        PipedInputStream in = new PipedInputStream(out, 1 << 12);
        write(out, "{\"code\":\"observation_revoked\",\"message\":\"private\",\"retry\":\"after_change\"}");
        out.close();
        EventStream s = EventStream.start(
                CompletableFuture.completedFuture(new EventStream.Opened(403, HttpHeaders.of(Map.of(), (a, b) -> true), in)),
                new CompletableFuture<>(),
                Duration.ofSeconds(30));
        ApiException e = assertThrows(ApiException.class, () -> s.next(Duration.ofSeconds(10)));
        assertEquals(ErrorCode.OBSERVATION_REVOKED, e.code());
        assertTrue(e.operation().isEmpty());

        EventStream html = EventStream.start(
                CompletableFuture.completedFuture(new EventStream.Opened(
                        200,
                        HttpHeaders.of(Map.of("Content-Type", List.of("text/html")), (a, b) -> true),
                        new ByteArrayInputStream(new byte[0]))),
                new CompletableFuture<>(),
                Duration.ofSeconds(30));
        assertThrows(UnexpectedAnswerException.class, () -> html.next(Duration.ofSeconds(10)));
    }

    @Test
    @DisplayName("a stream that never opened fails as no answer; one closed before opening is abandoned")
    void neverOpened() throws Exception {
        EventStream slow = EventStream.start(
                CompletableFuture.failedFuture(new HttpTimeoutException("connect timed out")),
                new CompletableFuture<>(),
                Duration.ofSeconds(30));
        assertTrue(assertThrows(TransportException.class, () -> slow.next(Duration.ofSeconds(10))).timedOut());

        EventStream refused = EventStream.start(
                CompletableFuture.failedFuture(new ConnectException("refused")),
                new CompletableFuture<>(),
                Duration.ofSeconds(30));
        TransportException e = assertThrows(TransportException.class, () -> refused.next(Duration.ofSeconds(10)));
        assertInstanceOf(ConnectException.class, e.getCause());

        CompletableFuture<EventStream.Opened> pending = new CompletableFuture<>();
        CompletableFuture<Void> exchange = new CompletableFuture<>();
        EventStream waiting = EventStream.start(pending, exchange, Duration.ofSeconds(30));
        waiting.close();
        assertTrue(exchange.isCancelled());
        assertTrue(pending.isCancelled());
        assertTrue(waiting.next(Duration.ofSeconds(1)).isEmpty());
    }
}
