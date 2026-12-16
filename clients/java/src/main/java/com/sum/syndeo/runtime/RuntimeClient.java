package com.sum.syndeo.runtime;

import com.sum.syndeo.runtime.Model.ActionResult;
import com.sum.syndeo.runtime.Model.ActorToken;
import com.sum.syndeo.runtime.Model.Capabilities;
import com.sum.syndeo.runtime.Model.ControlChange;
import com.sum.syndeo.runtime.Model.CreateSession;
import com.sum.syndeo.runtime.Model.DeletionReport;
import com.sum.syndeo.runtime.Model.ElementList;
import com.sum.syndeo.runtime.Model.FieldInfo;
import com.sum.syndeo.runtime.Model.FieldList;
import com.sum.syndeo.runtime.Model.FieldValue;
import com.sum.syndeo.runtime.Model.FieldVerification;
import com.sum.syndeo.runtime.Model.InputAccepted;
import com.sum.syndeo.runtime.Model.IssueActorToken;
import com.sum.syndeo.runtime.Model.KeyEvent;
import com.sum.syndeo.runtime.Model.Locator;
import com.sum.syndeo.runtime.Model.NavigationResult;
import com.sum.syndeo.runtime.Model.Observation;
import com.sum.syndeo.runtime.Model.OptionChoice;
import com.sum.syndeo.runtime.Model.PageState;
import com.sum.syndeo.runtime.Model.PointerEvent;
import com.sum.syndeo.runtime.Model.RequestControl;
import com.sum.syndeo.runtime.Model.SessionInfo;
import com.sum.syndeo.runtime.Model.SessionStatus;
import com.sum.syndeo.runtime.Model.StreamTicket;
import com.sum.syndeo.runtime.Model.TransferControl;
import com.sum.syndeo.runtime.Model.VisibleText;
import com.sum.syndeo.runtime.Model.WaitCondition;
import java.io.IOException;
import java.io.InputStream;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpHeaders;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.HttpTimeoutException;
import java.nio.charset.StandardCharsets;
import java.security.SecureRandom;
import java.time.Duration;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Optional;
import java.util.concurrent.CancellationException;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import java.util.function.Function;
import java.util.regex.Pattern;
import javax.net.ssl.SSLContext;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.node.ArrayNode;
import tools.jackson.databind.node.ObjectNode;

/**
 * A client of the runtime's API v1, holding one credential. The tenant comes from the credential;
 * there is nothing else to set.
 *
 * <p>It speaks HTTPS (HTTP/1.1) with the JDK's own {@code java.net.http.HttpClient}: certificates
 * are verified by PKIX and the host name is checked, always. Requests and answers share pooled
 * connections; each event stream has a connection of its own from a separate pool.
 *
 * <p>Calls block until answered. Interrupting a blocked call's thread, or cancelling the future
 * {@link #callAsync} returns, stops the client waiting and closes the request's connection. It
 * cancels and undoes nothing on the runtime: the request may never have arrived, may still be
 * running, or may have finished. See {@link TransportException} for what may be done next.
 *
 * <p>Nothing is retried by this client. A consequential operation ({@link Keyed#REQUIRED}) is sent
 * with a fresh idempotency key unless one is given; to retry it after a {@link
 * TransportException}, send the same body with {@link TransportException#idempotencyKey()}.
 */
public final class RuntimeClient {
    /** Time allowed beyond the runtime's own deadline for its answer to arrive. */
    static final long ANSWER_MARGIN_MS = 10_000;

    private static final SecureRandom RANDOM = new SecureRandom();
    private static final Pattern KEY = Pattern.compile("[A-Za-z0-9._:-]{8,128}");
    private static final Pattern TOKEN = Pattern.compile("[\\x21-\\x7e]+");
    private static final Pattern EVENTS_PATH = Pattern.compile("/v1/[A-Za-z0-9._~/-]+");
    private static final char[] HEX = "0123456789ABCDEF".toCharArray();
    private static final char[] HEX_LOWER = "0123456789abcdef".toCharArray();

    /** The two pools: requests, and event streams. */
    private record Transport(HttpClient requests, HttpClient streams) {
        static Transport over(SSLContext context) {
            return new Transport(client(context), client(context));
        }

        private static HttpClient client(SSLContext context) {
            return HttpClient.newBuilder()
                    .version(HttpClient.Version.HTTP_1_1)
                    .sslContext(context)
                    .sslParameters(Trust.parameters(context))
                    .connectTimeout(Duration.ofSeconds(10))
                    .followRedirects(HttpClient.Redirect.NEVER)
                    .build();
        }
    }

    private record Prepared(HttpRequest request, String key) {}

    private final String base;
    private final String token;
    private final Transport transport;

    private RuntimeClient(String base, String token, Transport transport) {
        this.base = base;
        this.token = token;
        this.transport = transport;
    }

    /**
     * A client verifying the runtime with the JDK's trusted CAs.
     *
     * @param base {@code https://host[:port]}
     * @param token an application credential or an actor token
     * @return the client
     */
    public static RuntimeClient create(URI base, String token) {
        return new RuntimeClient(checkBase(base), checkToken(token), Transport.over(Trust.system()));
    }

    /**
     * A client trusting exactly the CA certificates in {@code caPem}, and no others: for a
     * deployment with its own CA, and for tests. Verification, host name included, stays on.
     *
     * @param base {@code https://host[:port]}
     * @param token an application credential or an actor token
     * @param caPem one or more PEM certificates
     * @return the client
     * @throws IllegalArgumentException if {@code caPem} holds no certificate
     */
    public static RuntimeClient trusting(URI base, String token, byte[] caPem) {
        return new RuntimeClient(checkBase(base), checkToken(token), Transport.over(Trust.anchoredTo(caPem)));
    }

    /**
     * The same runtime and trust, and the same connection pools, with another credential.
     *
     * @param token the other credential
     * @return the client
     */
    public RuntimeClient as(String token) {
        return new RuntimeClient(base, checkToken(token), transport);
    }

    /** @return the runtime's address */
    public URI base() {
        return URI.create(base);
    }

    /** The credential is not shown. */
    @Override
    public String toString() {
        return "RuntimeClient[" + base + "]";
    }

    static String checkBase(URI base) {
        Objects.requireNonNull(base, "base");
        if (!"https".equalsIgnoreCase(base.getScheme())) {
            throw new IllegalArgumentException("the runtime is reached over https only, not " + base.getScheme());
        }
        if (base.getHost() == null
                || base.getRawUserInfo() != null
                || base.getRawQuery() != null
                || base.getRawFragment() != null) {
            throw new IllegalArgumentException("a runtime's address is https://host[:port], not " + base);
        }
        String s = base.toString();
        while (s.endsWith("/")) {
            s = s.substring(0, s.length() - 1);
        }
        return s;
    }

    static String checkToken(String token) {
        Objects.requireNonNull(token, "token");
        if (!TOKEN.matcher(token).matches()) {
            throw new IllegalArgumentException("a token is printable ASCII without spaces");
        }
        return token;
    }

    /**
     * A fresh idempotency key: {@code k-} and 32 hexadecimal digits from {@link SecureRandom}.
     *
     * @return the key
     */
    public static String newIdempotencyKey() {
        byte[] b = new byte[16];
        RANDOM.nextBytes(b);
        StringBuilder s = new StringBuilder("k-");
        for (byte x : b) {
            s.append(HEX_LOWER[(x >> 4) & 15]).append(HEX_LOWER[x & 15]);
        }
        return s.toString();
    }

    // ------------------------------------------------------------------ calls

    /**
     * Call any operation and wait for its answer.
     *
     * @param op the operation
     * @param ids identifiers for its path template ({@code session}, {@code tab}, {@code stream},
     *     {@code actor}), or null
     * @param jsonBody the request body, or null for none
     * @param key the idempotency key; null for a fresh one if the operation requires a key, else
     *     none
     * @param timeoutMs the runtime's deadline ({@code Syndeo-Timeout-Ms}), or null for the
     *     operation's default
     * @return the answer
     * @throws SyndeoException if it failed; {@link NotSentException} if nothing was sent
     */
    public Answer call(Operation op, Map<String, String> ids, String jsonBody, String key, Integer timeoutMs) {
        return exchange(op, ids, jsonBody == null ? null : jsonBody.getBytes(StandardCharsets.UTF_8), key, timeoutMs);
    }

    /**
     * Call any operation without a body.
     *
     * @param op the operation
     * @param ids identifiers for its path template, or null
     * @return the answer
     */
    public Answer call(Operation op, Map<String, String> ids) {
        return call(op, ids, null, null, null);
    }

    /**
     * Call any operation without waiting. The future fails with a {@link SyndeoException}; {@code
     * cancel(true)} abandons the request, which may already have reached the runtime.
     *
     * @param op the operation
     * @param ids identifiers for its path template, or null
     * @param jsonBody the request body, or null for none
     * @param key the idempotency key, or null
     * @param timeoutMs the runtime's deadline, or null
     * @return the answer, to come
     */
    public CompletableFuture<Answer> callAsync(
            Operation op, Map<String, String> ids, String jsonBody, String key, Integer timeoutMs) {
        Prepared p;
        try {
            p = prepare(op, ids, jsonBody == null ? null : jsonBody.getBytes(StandardCharsets.UTF_8), key, timeoutMs);
        } catch (NotSentException e) {
            return CompletableFuture.failedFuture(e);
        }
        CompletableFuture<HttpResponse<byte[]>> sent =
                transport.requests().sendAsync(p.request(), HttpResponse.BodyHandlers.ofByteArray());
        CompletableFuture<Answer> result = new CompletableFuture<>();
        sent.whenComplete(
                (r, e) -> {
                    if (e != null) {
                        result.completeExceptionally(noAnswer(op, p.key(), e));
                        return;
                    }
                    try {
                        result.complete(answer(op, r));
                    } catch (SyndeoException x) {
                        result.completeExceptionally(x);
                    }
                });
        result.whenComplete(
                (r, e) -> {
                    if (result.isCancelled()) {
                        sent.cancel(true);
                    }
                });
        return result;
    }

    Answer exchange(Operation op, Map<String, String> ids, byte[] body, String key, Integer timeoutMs) {
        Prepared p = prepare(op, ids, body, key, timeoutMs);
        HttpResponse<byte[]> r;
        try {
            r = transport.requests().send(p.request(), HttpResponse.BodyHandlers.ofByteArray());
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new TransportException(op, p.key(), "the calling thread was interrupted", false, true, e);
        } catch (IOException e) {
            throw noAnswer(op, p.key(), e);
        }
        return answer(op, r);
    }

    private Prepared prepare(Operation op, Map<String, String> ids, byte[] body, String key, Integer timeoutMs) {
        Objects.requireNonNull(op, "op");
        String path = op.path();
        if (ids != null) {
            for (Map.Entry<String, String> e : ids.entrySet()) {
                String slot = "{" + e.getKey() + "}";
                if (!path.contains(slot)) {
                    throw new NotSentException(op.wireName() + ": its path has no " + slot);
                }
                if (e.getValue() == null || e.getValue().isEmpty()) {
                    throw new NotSentException(op.wireName() + ": " + e.getKey() + " is empty");
                }
                path = path.replace(slot, segment(e.getValue()));
            }
        }
        if (path.indexOf('{') >= 0) {
            throw new NotSentException(op.wireName() + ": an identifier is missing in " + path);
        }
        if (timeoutMs != null && (timeoutMs < 1 || timeoutMs > op.maxTimeoutMs())) {
            throw new NotSentException(op.wireName() + ": a deadline is 1 to " + op.maxTimeoutMs() + " ms");
        }
        String sent = key;
        if (sent == null && op.keyed() == Keyed.REQUIRED) {
            sent = newIdempotencyKey();
        }
        if (sent != null) {
            if (op.keyed() == Keyed.NO) {
                throw new NotSentException(op.wireName() + " takes no idempotency key");
            }
            if (!KEY.matcher(sent).matches()) {
                throw new NotSentException(op.wireName() + ": an idempotency key is 8 to 128 of A-Z a-z 0-9 . _ : -");
            }
        }
        long wait = (timeoutMs != null ? timeoutMs : op.timeoutMs()) + ANSWER_MARGIN_MS;
        HttpRequest.Builder b = HttpRequest.newBuilder(URI.create(base + path))
                .timeout(Duration.ofMillis(wait))
                .header("Authorization", "Bearer " + token)
                .header("Accept", "application/json");
        if (body != null) {
            b.header("Content-Type", "application/json");
            b.method(op.method(), HttpRequest.BodyPublishers.ofByteArray(body));
        } else {
            b.method(op.method(), HttpRequest.BodyPublishers.noBody());
        }
        if (sent != null) {
            b.header("Idempotency-Key", sent);
        }
        if (timeoutMs != null) {
            b.header("Syndeo-Timeout-Ms", timeoutMs.toString());
        }
        return new Prepared(b.build(), sent);
    }

    /** An identifier as one path segment: everything but unreserved characters escaped. */
    static String segment(String id) {
        StringBuilder out = new StringBuilder(id.length());
        for (byte b : id.getBytes(StandardCharsets.UTF_8)) {
            int c = b & 0xff;
            boolean plain = (c >= 'A' && c <= 'Z')
                    || (c >= 'a' && c <= 'z')
                    || (c >= '0' && c <= '9')
                    || c == '-'
                    || c == '.'
                    || c == '_'
                    || c == '~';
            if (plain) {
                out.append((char) c);
            } else {
                out.append('%').append(HEX[c >> 4]).append(HEX[c & 15]);
            }
        }
        return out.toString();
    }

    static TransportException noAnswer(Operation op, String key, Throwable e) {
        Throwable cause = e;
        if (cause instanceof CompletionException && cause.getCause() != null) {
            cause = cause.getCause();
        }
        if (cause instanceof CancellationException) {
            return new TransportException(op, key, "cancelled", false, true, cause);
        }
        if (cause instanceof HttpTimeoutException) {
            return new TransportException(op, key, "timed out: " + cause.getMessage(), true, false, cause);
        }
        return new TransportException(op, key, String.valueOf(cause), false, false, cause);
    }

    static Answer answer(Operation op, HttpResponse<byte[]> r) {
        int status = r.statusCode();
        byte[] body = r.body() == null ? new byte[0] : r.body();
        if (status >= 400) {
            throw apiError(op, status, r.headers(), body);
        }
        if (status < 200 || status >= 300) {
            throw new UnexpectedAnswerException(op.wireName() + ": status " + status, null);
        }
        Long epoch = null;
        Optional<String> header = r.headers().firstValue("Syndeo-Control-Epoch");
        if (header.isPresent()) {
            try {
                epoch = Long.parseLong(header.get().trim());
            } catch (NumberFormatException e) {
                throw new UnexpectedAnswerException(op.wireName() + ": Syndeo-Control-Epoch is not a number", e);
            }
        }
        return new Answer(op, status, epoch, body);
    }

    static SyndeoException apiError(Operation op, int status, HttpHeaders headers, byte[] body) {
        try {
            JsonNode n = Json.parse(body);
            Duration after = headers.firstValue("Retry-After").flatMap(RuntimeClient::seconds).orElse(null);
            return new ApiException(
                    op,
                    new ErrorCode(Json.str(n, "code")),
                    Json.str(n, "message"),
                    new Retry(Json.str(n, "retry")),
                    Json.plain(Json.optField(n, "detail")),
                    status,
                    after);
        } catch (RuntimeException e) {
            String text = new String(body, 0, Math.min(body.length, 200), StandardCharsets.UTF_8);
            return new UnexpectedAnswerException(
                    (op == null ? "event stream" : op.wireName()) + ": status " + status + ": " + text, e);
        }
    }

    private static Optional<Duration> seconds(String v) {
        try {
            long s = Long.parseLong(v.trim());
            return s < 0 ? Optional.empty() : Optional.of(Duration.ofSeconds(s));
        } catch (NumberFormatException e) {
            return Optional.empty();
        }
    }

    private static <T> T decode(Answer a, Function<JsonNode, T> read) {
        try {
            return read.apply(Json.parse(a.rawBody()));
        } catch (RuntimeException e) {
            throw new UnexpectedAnswerException(a.operation().wireName() + ": " + e.getMessage(), e);
        }
    }

    private <T> T on(Operation op, String session, ObjectNode body, String key, Function<JsonNode, T> read) {
        Objects.requireNonNull(session, "session");
        return decode(exchange(op, Map.of("session", session), body == null ? null : Json.bytes(body), key, null), read);
    }

    private <T> T plain(Operation op, ObjectNode body, String key, Function<JsonNode, T> read) {
        return decode(exchange(op, null, body == null ? null : Json.bytes(body), key, null), read);
    }

    // ------------------------------------------------------------------ runtime and actors

    /** @return API versions, operations and this runtime's engine capabilities */
    public Capabilities capabilities() {
        return plain(Operation.CAPABILITIES, null, null, Capabilities::read);
    }

    /**
     * A token for an agent or a person, scoped by the application.
     *
     * @param req what the token is for
     * @return the token, shown once
     */
    public ActorToken issueActorToken(IssueActorToken req) {
        return plain(Operation.ISSUE_ACTOR_TOKEN, req.json(), null, ActorToken::read);
    }

    // ------------------------------------------------------------------ sessions

    /**
     * Create a session with a fresh idempotency key.
     *
     * @param req the session
     * @return it
     */
    public SessionInfo createSession(CreateSession req) {
        return createSession(req, null);
    }

    /**
     * Create a session with this idempotency key: sent again with the same key and body, the
     * runtime answers with the session it made the first time.
     *
     * @param req the session
     * @param key the key, or null for a fresh one
     * @return it
     */
    public SessionInfo createSession(CreateSession req, String key) {
        return plain(Operation.CREATE_SESSION, req.json(), key, SessionInfo::read);
    }

    /**
     * @param session the session
     * @return its configuration, lifecycle and control state
     */
    public SessionInfo getSession(String session) {
        return on(Operation.GET_SESSION, session, null, null, SessionInfo::read);
    }

    /** @return the tenant's sessions */
    public List<SessionInfo> listSessions() {
        return plain(Operation.LIST_SESSIONS, null, null, SessionInfo::readList);
    }

    /**
     * @param session the session
     * @return its status
     */
    public SessionStatus sessionStatus(String session) {
        return on(Operation.GET_SESSION_STATUS, session, null, null, SessionStatus::read);
    }

    /**
     * Stop the browser and delete the session's profile, downloads, buffers and records.
     *
     * @param session the session
     * @return what was removed
     */
    public DeletionReport deleteSession(String session) {
        return on(Operation.DELETE_SESSION, session, null, null, DeletionReport::read);
    }

    /**
     * Mark the task done; no further input is accepted, and streams end.
     *
     * @param session the session
     * @return the transition
     */
    public ControlChange completeSession(String session) {
        return on(Operation.COMPLETE_SESSION, session, null, null, ControlChange::read);
    }

    // ------------------------------------------------------------------ pages

    /**
     * Load an address in the active tab, at the epoch the caller acts on.
     *
     * @param session the session
     * @param epoch the control epoch
     * @param url http or https
     * @return the page after
     */
    public NavigationResult navigate(String session, long epoch, String url) {
        return navigate(session, epoch, url, null);
    }

    /**
     * {@link #navigate(String, long, String)} with an idempotency key.
     *
     * @param session the session
     * @param epoch the control epoch
     * @param url http or https
     * @param key the key, or null for a fresh one
     * @return the page after
     */
    public NavigationResult navigate(String session, long epoch, String url, String key) {
        ObjectNode b = Json.object();
        b.put("epoch", epoch);
        b.put("url", url);
        return on(Operation.NAVIGATE, session, b, key, NavigationResult::read);
    }

    /**
     * @param session the session
     * @return the active tab's state
     */
    public PageState pageState(String session) {
        return on(Operation.GET_PAGE_STATE, session, null, null, PageState::read);
    }

    /**
     * @param session the session
     * @return state, interactive elements, fields and visible text
     */
    public Observation observe(String session) {
        return on(Operation.OBSERVE_PAGE, session, Json.object(), null, Observation::read);
    }

    /**
     * @param session the session
     * @return form fields (sensitive values redacted)
     */
    public FieldList fields(String session) {
        return on(Operation.INSPECT_FIELDS, session, null, null, FieldList::read);
    }

    /**
     * @param session the session
     * @return the active tab's rendered text
     */
    public VisibleText text(String session) {
        return on(Operation.GET_VISIBLE_TEXT, session, null, null, VisibleText::read);
    }

    /**
     * @param session the session
     * @param locator how to find them
     * @param limit at most this many
     * @return the elements found
     */
    public ElementList find(String session, Locator locator, int limit) {
        ObjectNode b = Json.object();
        b.set("locator", Model.json(locator));
        b.put("limit", limit);
        return on(Operation.INSPECT_ELEMENTS, session, b, null, ElementList::read);
    }

    /**
     * @param session the session
     * @param element the field
     * @return what it holds
     */
    public FieldInfo readField(String session, String element) {
        ObjectNode b = Json.object();
        b.put("element", element);
        return on(Operation.READ_FIELD, session, b, null, FieldInfo::read);
    }

    /**
     * @param session the session
     * @param element the field
     * @param expected the value it should hold
     * @return whether it does
     */
    public FieldVerification verifyField(String session, String element, FieldValue expected) {
        ObjectNode b = Json.object();
        b.put("element", element);
        b.set("expected", Model.json(expected));
        return on(Operation.VERIFY_FIELD, session, b, null, FieldVerification::read);
    }

    /**
     * Wait until a condition holds, for at most the runtime's deadline. If it does not hold in
     * time, the runtime answers {@code timeout}.
     *
     * @param session the session
     * @param condition what to wait for
     * @param timeoutMs the deadline, or null for the operation's default
     * @return the page when it held
     */
    public PageState waitFor(String session, WaitCondition condition, Integer timeoutMs) {
        Objects.requireNonNull(session, "session");
        ObjectNode b = Json.object();
        b.set("condition", Model.json(condition));
        return decode(
                exchange(Operation.WAIT_FOR_CONDITION, Map.of("session", session), Json.bytes(b), null, timeoutMs),
                PageState::read);
    }

    // ------------------------------------------------------------------ input on the page

    /**
     * Type text into a field.
     *
     * @param session the session
     * @param epoch the control epoch
     * @param element the field
     * @param text the text
     * @param replace whether to replace what it holds
     * @param key the idempotency key, or null for a fresh one
     * @return what happened
     */
    public ActionResult typeText(String session, long epoch, String element, String text, boolean replace, String key) {
        ObjectNode b = Json.object();
        b.put("epoch", epoch);
        b.put("element", element);
        b.put("text", text);
        b.put("replace", replace);
        return on(Operation.TYPE, session, b, key, ActionResult::read);
    }

    /**
     * Click an element.
     *
     * @param session the session
     * @param epoch the control epoch
     * @param element the element
     * @param key the idempotency key, or null for a fresh one
     * @return what happened
     */
    public ActionResult click(String session, long epoch, String element, String key) {
        return on(Operation.CLICK, session, epochElement(epoch, element), key, ActionResult::read);
    }

    /**
     * Check a checkbox.
     *
     * @param session the session
     * @param epoch the control epoch
     * @param element the checkbox
     * @param key the idempotency key, or null for a fresh one
     * @return what happened
     */
    public ActionResult check(String session, long epoch, String element, String key) {
        return on(Operation.CHECK, session, epochElement(epoch, element), key, ActionResult::read);
    }

    /**
     * Choose an option of a select.
     *
     * @param session the session
     * @param epoch the control epoch
     * @param element the select
     * @param option which option
     * @param key the idempotency key, or null for a fresh one
     * @return what happened
     */
    public ActionResult select(String session, long epoch, String element, OptionChoice option, String key) {
        ObjectNode b = epochElement(epoch, element);
        b.set("option", Model.json(option));
        return on(Operation.SELECT, session, b, key, ActionResult::read);
    }

    private static ObjectNode epochElement(long epoch, String element) {
        ObjectNode b = Json.object();
        b.put("epoch", epoch);
        b.put("element", element);
        return b;
    }

    // ------------------------------------------------------------------ control

    /**
     * @param session the session
     * @param req take, acknowledge or ask for a person
     * @return the transition
     */
    public ControlChange requestControl(String session, RequestControl req) {
        return on(Operation.REQUEST_CONTROL, session, Model.json(req), null, ControlChange::read);
    }

    /**
     * @param session the session
     * @param req assign, offer, withdraw, accept or reconnect
     * @return the transition
     */
    public ControlChange transferControl(String session, TransferControl req) {
        return on(Operation.TRANSFER_CONTROL, session, Model.json(req), null, ControlChange::read);
    }

    /**
     * The application gives a paused session to an agent.
     *
     * @param session the session
     * @param agent the agent's actor id
     * @return the transition
     */
    public ControlChange assign(String session, String agent) {
        return transferControl(session, new TransferControl.Assign(agent));
    }

    /**
     * The actor whose connection dropped takes control back.
     *
     * @param session the session
     * @return the transition
     */
    public ControlChange reconnect(String session) {
        return transferControl(session, new TransferControl.Reconnect());
    }

    /**
     * @param session the session
     * @return the transition
     */
    public ControlChange releaseControl(String session) {
        return on(Operation.RELEASE_CONTROL, session, null, null, ControlChange::read);
    }

    /**
     * @param session the session
     * @return the transition
     */
    public ControlChange pause(String session) {
        return on(Operation.PAUSE_EXECUTION, session, null, null, ControlChange::read);
    }

    /**
     * @param session the session
     * @return the transition
     */
    public ControlChange enterPrivate(String session) {
        return on(Operation.ENTER_PRIVATE_MODE, session, null, null, ControlChange::read);
    }

    /**
     * Agent observation stays revoked after this, until {@link #allowAgentObservation}.
     *
     * @param session the session
     * @return the transition
     */
    public ControlChange exitPrivate(String session) {
        return on(Operation.EXIT_PRIVATE_MODE, session, null, null, ControlChange::read);
    }

    /**
     * @param session the session
     * @return the transition
     */
    public ControlChange allowAgentObservation(String session) {
        return on(Operation.ALLOW_AGENT_OBSERVATION, session, null, null, ControlChange::read);
    }

    // ------------------------------------------------------------------ remote view

    /**
     * Ask for a stream of the page; open it with {@link #events(StreamTicket)}, with this same
     * credential.
     *
     * @param session the session
     * @param maxFps at most this many frames a second
     * @return the ticket
     */
    public StreamTicket startStream(String session, int maxFps) {
        ObjectNode b = Json.object();
        b.put("max_fps", maxFps);
        return on(Operation.START_STREAM, session, b, null, StreamTicket::read);
    }

    /**
     * Pointer input aimed at the frame with {@code viewportRevision}. {@code seq} must rise with
     * each call; the runtime refuses input out of order.
     *
     * @param session the session
     * @param epoch the control epoch
     * @param viewportRevision the frame's
     * @param seq the sequence number
     * @param events the events
     * @return what was accepted
     */
    public InputAccepted pointer(String session, long epoch, long viewportRevision, long seq, List<PointerEvent> events) {
        ObjectNode b = Json.object();
        b.put("epoch", epoch);
        b.put("viewport_revision", viewportRevision);
        b.put("seq", seq);
        ArrayNode a = b.putArray("events");
        for (PointerEvent e : events) {
            a.add(e.json());
        }
        return on(Operation.SEND_POINTER_INPUT, session, b, null, InputAccepted::read);
    }

    /**
     * Keyboard input. {@code seq} must rise with each call.
     *
     * @param session the session
     * @param epoch the control epoch
     * @param seq the sequence number
     * @param events the events
     * @return what was accepted
     */
    public InputAccepted keyboard(String session, long epoch, long seq, List<KeyEvent> events) {
        ObjectNode b = Json.object();
        b.put("epoch", epoch);
        b.put("seq", seq);
        ArrayNode a = b.putArray("events");
        for (KeyEvent e : events) {
            a.add(Model.json(e));
        }
        return on(Operation.SEND_KEYBOARD_INPUT, session, b, null, InputAccepted::read);
    }

    /**
     * Open a stream's events, on a connection of its own. A ticket opens one connection.
     *
     * @param ticket from {@link #startStream}
     * @return the stream; close it to close the connection
     */
    public EventStream events(StreamTicket ticket) {
        return events(ticket.eventsPath());
    }

    /**
     * Open a stream's events by path.
     *
     * @param path {@code /v1/sessions/{session}/streams/{stream}/events}
     * @return the stream; close it to close the connection
     * @throws NotSentException if the path is not one of this API's
     */
    public EventStream events(String path) {
        if (!EVENTS_PATH.matcher(path).matches() || path.contains("//") || path.contains("..")) {
            throw new NotSentException("not an event stream's path: " + path);
        }
        HttpRequest req = HttpRequest.newBuilder(URI.create(base + path))
                .header("Authorization", "Bearer " + token)
                .header("Accept", "text/event-stream")
                .GET()
                .build();
        CompletableFuture<HttpResponse<InputStream>> exchange =
                transport.streams().sendAsync(req, HttpResponse.BodyHandlers.ofInputStream());
        CompletableFuture<EventStream.Opened> opening =
                exchange.thenApply(r -> new EventStream.Opened(r.statusCode(), r.headers(), r.body()));
        return EventStream.start(opening, exchange, EventStream.IDLE_LIMIT);
    }
}
