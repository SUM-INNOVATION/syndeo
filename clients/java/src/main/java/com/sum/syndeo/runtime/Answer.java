package com.sum.syndeo.runtime;

import java.nio.charset.StandardCharsets;
import java.util.OptionalLong;

/** An answer: status, body, and the session's control epoch if the runtime reported one. */
public final class Answer {
    private final Operation operation;
    private final int status;
    private final Long epoch;
    private final byte[] body;

    Answer(Operation operation, int status, Long epoch, byte[] body) {
        this.operation = operation;
        this.status = status;
        this.epoch = epoch;
        this.body = body;
    }

    /** The operation answered. */
    public Operation operation() {
        return operation;
    }

    /** The HTTP status. */
    public int status() {
        return status;
    }

    /** {@code Syndeo-Control-Epoch}, on every answer that concerns a session. */
    public OptionalLong epoch() {
        return epoch == null ? OptionalLong.empty() : OptionalLong.of(epoch);
    }

    /** The body's bytes (JSON). */
    public byte[] body() {
        return body.clone();
    }

    /** The body as text. */
    public String bodyText() {
        return new String(body, StandardCharsets.UTF_8);
    }

    byte[] rawBody() {
        return body;
    }
}
