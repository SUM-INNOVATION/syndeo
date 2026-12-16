package com.sum.syndeo.runtime;

import com.sum.syndeo.runtime.Model.StreamMessage;
import java.io.FilterInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.http.HttpHeaders;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.ArrayDeque;
import java.util.Iterator;
import java.util.Optional;
import java.util.concurrent.CancellationException;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.ScheduledFuture;
import java.util.concurrent.TimeUnit;

/**
 * A stream's events, on a connection of its own: a stream never shares the connections requests
 * use, so no request waits behind it ({@code integration.md}, rule 5).
 *
 * <p>A thread of the stream's own reads it. Frames are latest-wins: if the reader of this stream
 * falls behind, older frames are dropped and only the newest {@value #FRAMES_KEPT} are kept;
 * control, revocation and end events are never dropped. If nothing at all arrives for 30 seconds
 * (the runtime sends a keepalive every 5), the stream fails with a {@link TransportException}.
 *
 * <p>{@link #close()} closes the connection; the runtime then stops the stream, and if this was
 * the last stream of the actor holding control, the session becomes {@code disconnected}.
 */
public final class EventStream implements AutoCloseable {
    /** Silence longer than this ends the stream. */
    static final Duration IDLE_LIMIT = Duration.ofSeconds(30);
    /** The longest line (one event's data) read. */
    static final int LINE_LIMIT = 32 * 1024 * 1024;
    /** Frames kept for a reader that falls behind. */
    public static final int FRAMES_KEPT = 8;

    private static final ScheduledExecutorService WATCH =
            Executors.newSingleThreadScheduledExecutor(
                    r -> {
                        Thread t = new Thread(r, "syndeo-stream-watch");
                        t.setDaemon(true);
                        return t;
                    });

    /** The HTTP response, once its head has arrived. */
    record Opened(int status, HttpHeaders headers, InputStream body) {}

    private final CompletableFuture<Opened> opening;
    private final CompletableFuture<?> exchange;
    private final Duration idleLimit;
    private final Object lock = new Object();
    private final ArrayDeque<StreamMessage> queue = new ArrayDeque<>();
    private int frames;
    private SyndeoException failure;
    private boolean finished;
    private boolean closed;
    private InputStream body;
    private Thread reader;
    private ScheduledFuture<?> watch;
    private volatile long lastHeard;

    private EventStream(CompletableFuture<Opened> opening, CompletableFuture<?> exchange, Duration idleLimit) {
        this.opening = opening;
        this.exchange = exchange;
        this.idleLimit = idleLimit;
    }

    /**
     * Read the stream {@code opening} delivers. Cancelling {@code exchange} abandons the HTTP
     * exchange before its head arrives.
     */
    static EventStream start(CompletableFuture<Opened> opening, CompletableFuture<?> exchange, Duration idleLimit) {
        EventStream s = new EventStream(opening, exchange, idleLimit);
        s.lastHeard = System.nanoTime();
        Thread t = new Thread(s::read, "syndeo-events");
        t.setDaemon(true);
        long period = Math.max(10, idleLimit.toMillis() / 4);
        synchronized (s.lock) {
            s.reader = t;
            s.watch = WATCH.scheduleAtFixedRate(s::checkIdle, period, period, TimeUnit.MILLISECONDS);
        }
        t.start();
        return s;
    }

    /**
     * The next event, waiting at most {@code within}. Empty if none came in that time, or if the
     * stream has finished ({@link #isFinished()} tells which). Events already received are
     * delivered before a failure is thrown.
     *
     * @param within how long to wait
     * @return the event, if one came
     * @throws InterruptedException if the waiting thread is interrupted
     * @throws SyndeoException if the stream failed: refused by the runtime ({@link ApiException}),
     *     lost or silent ({@link TransportException}), or unreadable
     */
    public Optional<StreamMessage> next(Duration within) throws InterruptedException {
        long deadline = System.nanoTime() + within.toNanos();
        synchronized (lock) {
            while (true) {
                StreamMessage m = queue.pollFirst();
                if (m != null) {
                    if (m instanceof StreamMessage.FrameMessage) {
                        frames--;
                    }
                    return Optional.of(m);
                }
                if (failure != null) {
                    throw failure;
                }
                if (finished || closed) {
                    return Optional.empty();
                }
                long left = deadline - System.nanoTime();
                if (left <= 0) {
                    return Optional.empty();
                }
                TimeUnit.NANOSECONDS.timedWait(lock, left);
            }
        }
    }

    /**
     * Whether the stream has ended: the runtime ended it, it failed, or it was closed. Events
     * received before may still be waiting for {@link #next}.
     *
     * @return whether it has ended
     */
    public boolean isFinished() {
        synchronized (lock) {
            return finished || closed;
        }
    }

    /** Close the connection. Events not yet taken are dropped. */
    @Override
    public void close() {
        synchronized (lock) {
            if (closed) {
                return;
            }
            closed = true;
            queue.clear();
            frames = 0;
            lock.notifyAll();
        }
        abandon();
    }

    private void read() {
        Opened o;
        try {
            o = opening.get();
        } catch (InterruptedException | CancellationException e) {
            end(null);
            return;
        } catch (ExecutionException e) {
            end(RuntimeClient.noAnswer(null, null, e.getCause()));
            return;
        }
        synchronized (lock) {
            body = o.body();
            if (closed) {
                quietly(body);
                return;
            }
        }
        heard();
        try (InputStream in = o.body()) {
            if (o.status() >= 400) {
                end(RuntimeClient.apiError(null, o.status(), o.headers(), in.readNBytes(64 * 1024)));
                return;
            }
            if (o.status() != 200) {
                end(new UnexpectedAnswerException("event stream: status " + o.status(), null));
                return;
            }
            String type = o.headers().firstValue("Content-Type").orElse("");
            if (!type.startsWith("text/event-stream")) {
                end(new UnexpectedAnswerException("event stream: " + type + ", not text/event-stream", null));
                return;
            }
            LineReader lines = new LineReader(new Heard(in), LINE_LIMIT);
            EventParser parser = new EventParser();
            String line;
            while ((line = lines.next()) != null) {
                String data = parser.feed(line);
                if (data == null) {
                    continue;
                }
                StreamMessage m;
                try {
                    m = Model.streamMessage(Json.parse(data.getBytes(StandardCharsets.UTF_8)));
                } catch (RuntimeException e) {
                    end(new UnexpectedAnswerException("event stream: an event: " + e.getMessage(), e));
                    abandon();
                    return;
                }
                offer(m);
            }
            end(null);
        } catch (IOException e) {
            end(RuntimeClient.noAnswer(null, null, e));
        }
    }

    private void offer(StreamMessage m) {
        synchronized (lock) {
            if (finished || closed) {
                return;
            }
            if (m instanceof StreamMessage.FrameMessage) {
                if (frames >= FRAMES_KEPT) {
                    Iterator<StreamMessage> it = queue.iterator();
                    while (it.hasNext()) {
                        if (it.next() instanceof StreamMessage.FrameMessage) {
                            it.remove();
                            frames--;
                            break;
                        }
                    }
                }
                frames++;
            }
            queue.addLast(m);
            lock.notifyAll();
        }
    }

    /** The stream ended: normally if {@code why} is null. A closed stream records no failure. */
    private void end(SyndeoException why) {
        ScheduledFuture<?> w;
        synchronized (lock) {
            w = watch;
            if (!finished) {
                finished = true;
                if (why != null && !closed) {
                    failure = why;
                }
                lock.notifyAll();
            }
        }
        if (w != null) {
            w.cancel(false);
        }
    }

    private void checkIdle() {
        if (System.nanoTime() - lastHeard > idleLimit.toNanos()) {
            end(new TransportException(
                    null, null, "nothing heard for " + idleLimit.toMillis() + " ms", true, false, null));
            abandon();
        }
    }

    private void heard() {
        lastHeard = System.nanoTime();
    }

    /** Let go of the connection, whatever state it is in. */
    private void abandon() {
        exchange.cancel(true);
        opening.cancel(true);
        InputStream b;
        Thread r;
        ScheduledFuture<?> w;
        synchronized (lock) {
            b = body;
            r = reader;
            w = watch;
        }
        if (w != null) {
            w.cancel(false);
        }
        if (b != null) {
            quietly(b);
        }
        if (r != null && r != Thread.currentThread()) {
            r.interrupt();
        }
    }

    private static void quietly(InputStream in) {
        try {
            in.close();
        } catch (IOException e) {
            // Closing to let go of it; nothing more to do.
        }
    }

    /** Every byte read counts as being heard from. */
    private final class Heard extends FilterInputStream {
        Heard(InputStream in) {
            super(in);
        }

        @Override
        public int read() throws IOException {
            int b = super.read();
            heard();
            return b;
        }

        @Override
        public int read(byte[] b, int off, int len) throws IOException {
            int n = super.read(b, off, len);
            heard();
            return n;
        }
    }
}
