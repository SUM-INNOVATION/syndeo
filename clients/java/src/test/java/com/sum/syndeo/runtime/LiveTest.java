package com.sum.syndeo.runtime;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assertions.fail;

import com.sum.syndeo.runtime.Model.ActorKind;
import com.sum.syndeo.runtime.Model.Caller;
import com.sum.syndeo.runtime.Model.Capabilities;
import com.sum.syndeo.runtime.Model.ControlChange;
import com.sum.syndeo.runtime.Model.CreateSession;
import com.sum.syndeo.runtime.Model.DeletionReport;
import com.sum.syndeo.runtime.Model.FieldInfo;
import com.sum.syndeo.runtime.Model.FieldValue;
import com.sum.syndeo.runtime.Model.Frame;
import com.sum.syndeo.runtime.Model.ImageFormat;
import com.sum.syndeo.runtime.Model.IssueActorToken;
import com.sum.syndeo.runtime.Model.NetworkPolicy;
import com.sum.syndeo.runtime.Model.Phase;
import com.sum.syndeo.runtime.Model.PointerEvent;
import com.sum.syndeo.runtime.Model.ProfileKind;
import com.sum.syndeo.runtime.Model.RequestControl;
import com.sum.syndeo.runtime.Model.SessionInfo;
import com.sum.syndeo.runtime.Model.StreamMessage;
import com.sum.syndeo.runtime.Model.StreamTicket;
import com.sum.syndeo.runtime.Model.WaitCondition;
import java.io.IOException;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.security.SecureRandom;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.CancellationException;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;
import java.util.function.BooleanSupplier;
import java.util.function.Predicate;
import javax.net.ssl.SSLHandshakeException;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.Timeout;
import org.junit.jupiter.api.extension.ExtendWith;
import org.junit.jupiter.api.extension.ExtensionContext;
import org.junit.jupiter.api.extension.TestWatcher;
import org.junit.jupiter.api.function.Executable;

/**
 * Against a running runtime with the mock engine. {@code crates/syndeo-runtime/tests/java_client.rs}
 * starts one, sets these, runs {@code build.py test --live}, and fails unless every test here
 * passed:
 *
 * <pre>
 *   SYNDEO_TEST_BASE        https://127.0.0.1:&lt;port&gt;
 *   SYNDEO_TEST_CA          the CA that issued the runtime's certificate (PEM)
 *   SYNDEO_TEST_OTHER_CA    a CA that did not (PEM)
 *   SYNDEO_TEST_RELAY_CERT  another certificate the CA issued for 127.0.0.1, and
 *   SYNDEO_TEST_RELAY_KEY   its key (PEM), for the relay that loses answers
 *   SYNDEO_TEST_APP_A       tenant A's application token
 *   SYNDEO_TEST_APP_B       tenant B's application token
 *   SYNDEO_TEST_RAN         a file each test that passes adds its name to
 * </pre>
 *
 * <p>Without them every test here fails; none is skipped. Nothing here is a browser: the mock's
 * frames are labelled test cards.
 */
@DisplayName("against the runtime")
@ExtendWith(LiveTest.Recorder.class)
@Timeout(value = 90, unit = TimeUnit.SECONDS)
class LiveTest {
    private static final List<String> SCOPES = List.of(
            "sessions:read", "browser:navigate", "browser:observe", "browser:interact", "media:view", "control");
    private static final String FORM = "https://forms.example/form";
    private static final Duration WAIT = Duration.ofSeconds(15);

    /** A suffix for this run's actor ids and labels: each JDK runs the suite against one runtime. */
    private static final String RUN = run();

    private static URI base;
    private static byte[] ca;
    private static byte[] otherCa;
    private static byte[] relayCert;
    private static byte[] relayKey;
    private static String tokenA;
    private static RuntimeClient appA;
    private static RuntimeClient appB;

    /** Adds each test that passed to {@code SYNDEO_TEST_RAN}. */
    static final class Recorder implements TestWatcher {
        @Override
        public void testSuccessful(ExtensionContext context) {
            String file = System.getenv("SYNDEO_TEST_RAN");
            if (file == null) {
                return;
            }
            try {
                Files.writeString(
                        Path.of(file),
                        context.getRequiredTestMethod().getName() + "\n",
                        StandardOpenOption.CREATE,
                        StandardOpenOption.APPEND);
            } catch (IOException e) {
                throw new IllegalStateException("could not record " + context.getDisplayName(), e);
            }
        }
    }

    private static String run() {
        String digits = "abcdefghijklmnopqrstuvwxyz234567";
        SecureRandom r = new SecureRandom();
        StringBuilder s = new StringBuilder();
        for (int i = 0; i < 8; i++) {
            s.append(digits.charAt(r.nextInt(digits.length())));
        }
        return s.toString();
    }

    private static String env(String name) {
        String v = System.getenv(name);
        if (v == null || v.isEmpty()) {
            fail(name + " is not set: java_client.rs runs this suite against a runtime");
        }
        return v;
    }

    @BeforeAll
    static void configure() throws IOException {
        base = URI.create(env("SYNDEO_TEST_BASE"));
        ca = Files.readAllBytes(Path.of(env("SYNDEO_TEST_CA")));
        otherCa = Files.readAllBytes(Path.of(env("SYNDEO_TEST_OTHER_CA")));
        relayCert = Files.readAllBytes(Path.of(env("SYNDEO_TEST_RELAY_CERT")));
        relayKey = Files.readAllBytes(Path.of(env("SYNDEO_TEST_RELAY_KEY")));
        env("SYNDEO_TEST_RAN");
        tokenA = env("SYNDEO_TEST_APP_A");
        appA = RuntimeClient.trusting(base, tokenA, ca);
        appB = RuntimeClient.trusting(base, env("SYNDEO_TEST_APP_B"), ca);
    }

    // ------------------------------------------------------------------ helpers

    private static String session(String label) {
        return appA.createSession(CreateSession.of(ProfileKind.EPHEMERAL)
                        .withNetwork(NetworkPolicy.allowing("https://forms.example"))
                        .withLabel(label + " " + RUN))
                .id();
    }

    private static String actorId(String name) {
        return "act_java" + name + RUN;
    }

    private static RuntimeClient actor(ActorKind kind, String name, String session) {
        return appA.as(appA.issueActorToken(
                        new IssueActorToken(kind, actorId(name), SCOPES, List.of(session), 600))
                .token());
    }

    /** Delete a session a test made, whatever state the test left it in. */
    private static void delete(String session) {
        try {
            appA.deleteSession(session);
        } catch (ApiException e) {
            if (!e.code().equals(ErrorCode.NOT_FOUND)) {
                throw e;
            }
        }
    }

    /** The error code {@code call} failed with; anything else fails the test. */
    private static ErrorCode code(Executable call) {
        try {
            call.execute();
        } catch (ApiException e) {
            return e.code();
        } catch (Throwable e) {
            fail("expected an error from the runtime, got " + e, e);
        }
        return fail("expected an error from the runtime, and the call succeeded");
    }

    /**
     * The next event {@code want} accepts, within {@link #WAIT}. A failure names {@code what}: the
     * mutation suite (ci/runtime/java-mutants.py) tells one wait from another by it.
     */
    private static StreamMessage next(EventStream events, String what, Predicate<StreamMessage> want)
            throws InterruptedException {
        long deadline = System.nanoTime() + WAIT.toNanos();
        while (System.nanoTime() < deadline) {
            Optional<StreamMessage> m = events.next(Duration.ofNanos(Math.max(1, deadline - System.nanoTime())));
            if (m.isEmpty()) {
                if (events.isFinished()) {
                    break;
                }
                continue;
            }
            if (want.test(m.get())) {
                return m.get();
            }
        }
        return fail(what + ": no such event within " + WAIT.toSeconds() + " s");
    }

    private static boolean isFrame(StreamMessage m) {
        return m instanceof StreamMessage.FrameMessage;
    }

    private static void eventually(String what, BooleanSupplier holds) throws InterruptedException {
        long deadline = System.nanoTime() + WAIT.toNanos();
        while (System.nanoTime() < deadline) {
            if (holds.getAsBoolean()) {
                return;
            }
            Thread.sleep(50);
        }
        fail("not within " + WAIT.toSeconds() + " s: " + what);
    }

    private static long labelled(String label) {
        return appA.listSessions().stream().filter(s -> label.equals(s.label())).count();
    }

    private static boolean causedBy(Throwable e, Class<? extends Throwable> kind) {
        for (Throwable t = e; t != null; t = t.getCause()) {
            if (kind.isInstance(t)) {
                return true;
            }
        }
        return false;
    }

    private static final byte[] PNG = {(byte) 0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A};

    // ------------------------------------------------------------------ tests

    @Test
    @DisplayName("the mock says it is the mock, and unsandboxed")
    void theMockIsNamed() {
        Capabilities caps = appA.capabilities();
        assertEquals("mock", caps.engine().name());
        assertFalse(caps.engine().sandboxed());
        assertTrue(caps.apiVersions().stream().anyMatch(v -> v.major() == 1));
    }

    @Test
    @DisplayName("a server another CA vouches for is refused, and so is one the JDK's CAs do not")
    void otherAuthoritiesAreRefused() {
        for (RuntimeClient c : List.of(
                RuntimeClient.trusting(base, "sya_unused", otherCa), RuntimeClient.create(base, "sya_unused"))) {
            TransportException e = assertThrows(TransportException.class, c::capabilities);
            assertTrue(causedBy(e, SSLHandshakeException.class), "refused at the handshake: " + e);
        }
    }

    @Test
    @DisplayName("a name the certificate does not carry is refused, though its CA is trusted")
    void theHostNameIsChecked() {
        URI byName = URI.create("https://localhost:" + base.getPort());
        TransportException e = assertThrows(
                TransportException.class, () -> RuntimeClient.trusting(byName, "sya_unused", ca).capabilities());
        // Connected (the runtime listens on 127.0.0.1), and refused at the certificate.
        assertTrue(causedBy(e, SSLHandshakeException.class), "refused at the handshake: " + e);
    }

    @Test
    @DisplayName("one key creates one session; another tenant cannot see or delete it")
    void sessionsAreKeyedAndTenantBound() {
        String key = RuntimeClient.newIdempotencyKey();
        String label = "keyed " + RUN;
        CreateSession body = CreateSession.of(ProfileKind.EPHEMERAL).withLabel(label);
        SessionInfo first = appA.createSession(body, key);
        try {
            SessionInfo again = appA.createSession(body, key);
            assertEquals(first.id(), again.id(), "the stored result, not a second session");
            assertEquals(1, labelled(label));
            CreateSession changed = CreateSession.of(ProfileKind.EPHEMERAL).withLabel(label + ", but different");
            assertEquals(ErrorCode.IDEMPOTENCY_KEY_REUSED, code(() -> appA.createSession(changed, key)));

            assertEquals(ErrorCode.NOT_FOUND, code(() -> appB.getSession(first.id())));
            assertEquals(ErrorCode.NOT_FOUND, code(() -> appB.deleteSession(first.id())));
            assertTrue(appB.listSessions().stream().noneMatch(s -> s.id().equals(first.id())));

            DeletionReport report = appA.deleteSession(first.id());
            assertEquals(first.id(), report.session());
            assertTrue(report.profileRemoved());
            assertEquals(ErrorCode.NOT_FOUND, code(() -> appA.getSession(first.id())));
        } finally {
            delete(first.id());
        }
    }

    @Test
    @DisplayName("an agent acts at its epoch, and a person's takeover fences it")
    void takeoverFencesTheAgent() {
        String s = session("fencing");
        try {
            RuntimeClient agent = actor(ActorKind.AGENT, "agent", s);
            RuntimeClient person = actor(ActorKind.HUMAN, "person", s);

            long e0 = appA.getSession(s).control().epoch();
            assertEquals(ErrorCode.NOT_CONTROLLER, code(() -> agent.navigate(s, e0, FORM)));
            ControlChange assigned = appA.assign(s, actorId("agent"));
            assertEquals(Phase.AGENT_CONTROLLED, assigned.control().phase());
            long epoch = assigned.control().epoch();

            agent.navigate(s, epoch, FORM);
            FieldInfo name = agent.fields(s).labelled("Full name").orElseThrow();
            agent.typeText(s, epoch, name.element(), "Ada Lovelace", true, null);
            assertEquals(new FieldValue.Text("Ada Lovelace"), agent.readField(s, name.element()).value());
            assertTrue(agent.verifyField(s, name.element(), new FieldValue.Text("Ada Lovelace")).matches());

            ControlChange taken = person.requestControl(s, new RequestControl.Take(false));
            assertEquals(Phase.HUMAN_CONTROLLED, taken.control().phase());
            assertTrue(taken.control().epoch() > epoch);
            assertEquals(new Caller.Human(actorId("person")), taken.by());
            assertEquals(
                    ErrorCode.STALE_EPOCH, code(() -> agent.typeText(s, epoch, name.element(), "x", false, null)));
            long now = taken.control().epoch();
            assertEquals(
                    ErrorCode.NOT_CONTROLLER, code(() -> agent.typeText(s, now, name.element(), "x", false, null)));
            assertEquals(ErrorCode.CONTROL_CONFLICT, code(() -> appA.assign(s, actorId("agent"))));

            // Every answer about the session carries the epoch.
            Answer answer = agent.call(Operation.GET_PAGE_STATE, Map.of("session", s));
            assertEquals(now, answer.epoch().orElseThrow());
        } finally {
            delete(s);
        }
    }

    @Test
    @DisplayName("private mode: agent and application see nothing, the agent's stream is revoked, the person still sees")
    void privateModeWithholdsThePage() throws Exception {
        String s = session("private");
        try {
            RuntimeClient agent = actor(ActorKind.AGENT, "agent2", s);
            RuntimeClient person = actor(ActorKind.HUMAN, "person2", s);
            long epoch = appA.assign(s, actorId("agent2")).control().epoch();
            agent.navigate(s, epoch, FORM);

            try (EventStream agentSees = agent.events(agent.startStream(s, 5));
                    EventStream personSees = person.events(person.startStream(s, 5))) {
                next(agentSees, "the agent's first event", m -> true);
                next(personSees, "the person's first event", m -> true);

                ControlChange taken = person.requestControl(s, new RequestControl.Take(true));
                assertTrue(taken.control().isPrivate());

                StreamMessage revoked = next(agentSees, "the agent's stream says it is revoked", m -> m instanceof StreamMessage.Revoked);
                assertInstanceOf(StreamMessage.Revoked.class, revoked);
                eventually("the agent's stream ends", agentSees::isFinished);

                assertEquals(ErrorCode.OBSERVATION_REVOKED, code(() -> agent.observe(s)));
                assertEquals(ErrorCode.OBSERVATION_REVOKED, code(() -> agent.text(s)));
                assertEquals(ErrorCode.OBSERVATION_REVOKED, code(() -> agent.startStream(s, 5)));
                assertEquals(ErrorCode.OBSERVATION_REVOKED, code(() -> appA.observe(s)));

                assertEquals("https://forms.example", person.pageState(s).origin());
                next(personSees, "the person's stream says private",
                        m -> m instanceof StreamMessage.ControlMessage c && c.control().isPrivate());
                assertFalse(personSees.isFinished(), "the person's own view goes on");

                // Leaving private mode does not give observation back by itself.
                assertFalse(person.exitPrivate(s).control().isPrivate());
                assertEquals(ErrorCode.OBSERVATION_REVOKED, code(() -> agent.observe(s)));
                assertTrue(person.allowAgentObservation(s).control().agentObservation());
                assertNotNull(agent.observe(s).state());
            }
        } finally {
            delete(s);
        }
    }

    @Test
    @DisplayName("eight streams hold connections of their own, and requests are answered meanwhile")
    void streamsHaveConnectionsOfTheirOwn() throws Exception {
        String s = session("streams");
        List<EventStream> others = new ArrayList<>();
        ExecutorService pool = Executors.newFixedThreadPool(28);
        try {
            RuntimeClient person = actor(ActorKind.HUMAN, "viewer", s);
            try (EventStream events = person.events(person.startStream(s, 10))) {
                // Seven more, the most a session has: each holds a connection, and none waits for
                // another to end.
                CountDownLatch framed = new CountDownLatch(7);
                for (int i = 0; i < 7; i++) {
                    EventStream e = person.events(person.startStream(s, 2));
                    others.add(e);
                    pool.execute(() -> {
                        try {
                            next(e, "a frame on one of seven more streams", LiveTest::isFrame);
                            framed.countDown();
                        } catch (InterruptedException | AssertionError x) {
                            // Counted as missing below.
                        }
                    });
                }
                assertTrue(framed.await(WAIT.toSeconds(), TimeUnit.SECONDS), "every stream showed a frame");

                Frame frame = ((StreamMessage.FrameMessage) next(events, "a frame", LiveTest::isFrame)).frame();
                assertEquals(ImageFormat.PNG, frame.format());
                assertEquals(640, frame.width());
                assertEquals(400, frame.height());
                assertArrayEquals(PNG, Arrays.copyOf(frame.image().orElseThrow(), 8));

                // While eight streams hold connections, other calls are not queued behind them.
                List<Future<SessionInfo>> answers = new ArrayList<>();
                for (int i = 0; i < 20; i++) {
                    answers.add(pool.submit(() -> person.getSession(s)));
                }
                for (Future<SessionInfo> a : answers) {
                    assertEquals(s, a.get(WAIT.toSeconds(), TimeUnit.SECONDS).id());
                }

                // The person takes over; the stream says so.
                ControlChange taken = person.requestControl(s, new RequestControl.Take(false));
                long epoch = taken.control().epoch();
                StreamMessage control = next(
                        events, "the person's takeover", m -> m instanceof StreamMessage.ControlMessage c && c.control().epoch() == epoch);
                assertEquals(Phase.HUMAN_CONTROLLED, ((StreamMessage.ControlMessage) control).control().phase());

                // The person's pointer reaches the engine and shows in a later frame.
                assertEquals(1, person.pointer(
                                s, epoch, frame.viewportRevision(), 1, List.of(PointerEvent.move(320, 200)))
                        .seq());
                next(events, "a frame showing the pointer",
                        m -> isFrame(m) && !((StreamMessage.FrameMessage) m).frame().data().equals(frame.data()));

                // Input out of order is refused.
                assertNotNull(code(() -> person.pointer(
                        s, epoch, frame.viewportRevision(), 1, List.of(PointerEvent.move(10, 10)))));
            }
        } finally {
            others.forEach(EventStream::close);
            pool.shutdownNow();
            delete(s);
        }
    }

    @Test
    @DisplayName("closing a stream gives its place back to the session")
    void closingAStreamFreesItsPlace() throws Exception {
        String s = session("slots");
        List<EventStream> open = new ArrayList<>();
        try {
            RuntimeClient person = actor(ActorKind.HUMAN, "slots", s);
            for (int i = 0; i < 8; i++) {
                EventStream e = person.events(person.startStream(s, 2));
                open.add(e);
                next(e, "a stream's first event", m -> true);
            }
            assertEquals(ErrorCode.RESOURCE_EXHAUSTED, code(() -> person.startStream(s, 2)));

            open.remove(0).close();
            AtomicReference<StreamTicket> ticket = new AtomicReference<>();
            eventually("a ninth stream starts once one has closed", () -> {
                try {
                    ticket.set(person.startStream(s, 2));
                    return true;
                } catch (ApiException e) {
                    assertEquals(ErrorCode.RESOURCE_EXHAUSTED, e.code());
                    return false;
                }
            });
            EventStream ninth = person.events(ticket.get());
            open.add(ninth);
            next(ninth, "the ninth stream's first event", m -> true);
        } finally {
            open.forEach(EventStream::close);
            delete(s);
        }
    }

    @Test
    @DisplayName("a holder whose only view drops is disconnected, and takes control back by reconnecting")
    void aDroppedViewDisconnectsItsHolder() throws Exception {
        String s = session("disconnect");
        try {
            RuntimeClient person = actor(ActorKind.HUMAN, "dropper", s);
            long epoch = person.requestControl(s, new RequestControl.Take(false)).control().epoch();
            try (EventStream view = person.events(person.startStream(s, 2))) {
                next(view, "the first event", m -> true);
            }
            eventually("the session is disconnected",
                    () -> appA.getSession(s).control().phase().equals(Phase.DISCONNECTED));
            ControlChange back = person.reconnect(s);
            assertEquals(Phase.HUMAN_CONTROLLED, back.control().phase());
            assertEquals(new Caller.Human(actorId("dropper")), back.control().holder());
            assertTrue(back.control().epoch() > epoch);
        } finally {
            delete(s);
        }
    }

    @Test
    @DisplayName("completing the task ends its streams")
    void completingEndsTheStreams() throws Exception {
        String s = session("complete");
        try {
            RuntimeClient agent = actor(ActorKind.AGENT, "finisher", s);
            appA.assign(s, actorId("finisher"));
            try (EventStream view = agent.events(agent.startStream(s, 2))) {
                next(view, "the first event", m -> true);
                assertEquals(Phase.COMPLETED, appA.completeSession(s).control().phase());
                next(view, "the stream says it ended", m -> m instanceof StreamMessage.Ended);
                eventually("the stream ends", view::isFinished);
                assertTrue(view.next(Duration.ofMillis(100)).isEmpty());
            }
        } finally {
            delete(s);
        }
    }

    @Test
    @DisplayName("an answer lost on the way back: sent again with the same key, the runtime made one session")
    void aLostAnswerIsRetriedWithTheSameKey() throws Exception {
        try (Relay relay = new Relay(relayCert, relayKey, ca, base)) {
            RuntimeClient viaRelay = RuntimeClient.trusting(relay.base(), tokenA, ca);
            String label = "lost answer " + RUN;
            CreateSession body = CreateSession.of(ProfileKind.EPHEMERAL).withLabel(label);

            relay.mode = Relay.Mode.DROP_ANSWER;
            TransportException lost = assertThrows(TransportException.class, () -> viaRelay.createSession(body));
            assertEquals(IfNoAnswer.SAME_KEY, lost.ifNoAnswer());
            assertFalse(lost.timedOut());
            String key = lost.idempotencyKey().orElseThrow();
            assertEquals(1, relay.forwarded.get(), "the runtime answered; the client did not send it again by itself");
            assertEquals(1, labelled(label), "the runtime did make it");

            relay.mode = Relay.Mode.PASS;
            SessionInfo found = viaRelay.createSession(body, key);
            try {
                assertEquals(2, relay.forwarded.get());
                assertEquals(1, labelled(label), "sent again with the same key, still one session");
                assertEquals(label, found.label());
            } finally {
                delete(found.id());
            }
        }
    }

    @Test
    @DisplayName("a runtime that never answers: the client gives up at the deadline and margin")
    void aSilentRuntimeTimesOut() throws Exception {
        try (Relay relay = new Relay(relayCert, relayKey, ca, base)) {
            relay.mode = Relay.Mode.SILENT;
            RuntimeClient viaRelay = RuntimeClient.trusting(relay.base(), tokenA, ca);
            String label = "silent " + RUN;
            String body = new String(
                    Json.bytes(CreateSession.of(ProfileKind.EPHEMERAL).withLabel(label).json()), StandardCharsets.UTF_8);
            long start = System.nanoTime();
            TransportException e = assertThrows(
                    TransportException.class, () -> viaRelay.call(Operation.CREATE_SESSION, null, body, null, 1000));
            Duration took = Duration.ofNanos(System.nanoTime() - start);
            assertTrue(e.timedOut(), e.toString());
            assertFalse(e.cancelled());
            assertTrue(e.idempotencyKey().isPresent(), "a key to send again with");
            assertTrue(took.toMillis() >= 1000 + RuntimeClient.ANSWER_MARGIN_MS - 500, "took " + took);
            assertTrue(took.toMillis() < 1000 + RuntimeClient.ANSWER_MARGIN_MS + 5000, "took " + took);
            assertEquals(0, relay.forwarded.get());
            assertEquals(0, labelled(label), "nothing ran");
            eventually("the client hung up", () -> relay.hungUp.get() == 1);
        }
    }

    @Test
    @DisplayName("the runtime's own deadline answers timeout, to be reconciled")
    void theRuntimesDeadlineAnswersTimeout() {
        String s = session("deadline");
        try {
            long start = System.nanoTime();
            ApiException e = assertThrows(ApiException.class, () -> appA.waitFor(
                    s, new WaitCondition.TextContains("text no page here has " + RUN), 500));
            Duration took = Duration.ofNanos(System.nanoTime() - start);
            assertEquals(ErrorCode.TIMEOUT, e.code());
            assertEquals(Retry.RECONCILE, e.retry());
            assertEquals(504, e.status());
            assertTrue(took.toMillis() >= 400 && took.toMillis() < 10_000, "took " + took);
        } finally {
            delete(s);
        }
    }

    @Test
    @DisplayName("cancelling a call or interrupting its thread lets go of the request, and the client goes on")
    void cancellationLetsGo() throws Exception {
        try (Relay relay = new Relay(relayCert, relayKey, ca, base)) {
            relay.mode = Relay.Mode.SILENT;
            RuntimeClient viaRelay = RuntimeClient.trusting(relay.base(), tokenA, ca);

            CompletableFuture<Answer> pending = viaRelay.callAsync(Operation.CAPABILITIES, null, null, null, null);
            eventually("the request arrived", () -> relay.heard.get() == 1);
            long start = System.nanoTime();
            assertTrue(pending.cancel(true));
            assertThrows(CancellationException.class, pending::join);
            eventually("the connection was closed", () -> relay.hungUp.get() == 1);
            assertTrue(Duration.ofNanos(System.nanoTime() - start).toMillis() < 5000);

            AtomicReference<Throwable> thrown = new AtomicReference<>();
            AtomicReference<Boolean> flagged = new AtomicReference<>();
            Thread caller = new Thread(() -> {
                try {
                    viaRelay.capabilities();
                } catch (Throwable t) {
                    thrown.set(t);
                }
                flagged.set(Thread.currentThread().isInterrupted());
            });
            caller.start();
            eventually("the second request arrived", () -> relay.heard.get() == 2);
            caller.interrupt();
            caller.join(5000);
            assertFalse(caller.isAlive(), "the interrupted call returned");
            TransportException e = assertInstanceOf(TransportException.class, thrown.get());
            assertTrue(e.cancelled());
            assertTrue(flagged.get(), "the interrupt is kept for the caller");
            eventually("that connection was closed too", () -> relay.hungUp.get() == 2);

            relay.mode = Relay.Mode.PASS;
            assertEquals("mock", viaRelay.capabilities().engine().name());
            assertEquals(1, relay.forwarded.get(), "only the last call reached the runtime");
        }
    }
}
