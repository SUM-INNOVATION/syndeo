package com.sum.syndeo.runtime;

import java.time.Duration;
import java.util.Map;
import java.util.Optional;
import java.util.OptionalLong;

/** The runtime answered with an error. The message is for people; decide by code and retry. */
public final class ApiException extends SyndeoException {
    private static final long serialVersionUID = 1L;

    private final Operation operation;
    private final ErrorCode code;
    private final String runtimeMessage;
    private final Retry retry;
    private final Object detail;
    private final int status;
    private final Duration retryAfter;

    ApiException(
            Operation operation,
            ErrorCode code,
            String runtimeMessage,
            Retry retry,
            Object detail,
            int status,
            Duration retryAfter) {
        super((operation == null ? "event stream" : operation.wireName()) + ": " + code + ": " + runtimeMessage, null);
        this.operation = operation;
        this.code = code;
        this.runtimeMessage = runtimeMessage;
        this.retry = retry;
        this.detail = detail;
        this.status = status;
        this.retryAfter = retryAfter;
    }

    /** The operation called; empty for an event stream. */
    public Optional<Operation> operation() {
        return Optional.ofNullable(operation);
    }

    /** The error code. */
    public ErrorCode code() {
        return code;
    }

    /** The runtime's words, for people. */
    public String runtimeMessage() {
        return runtimeMessage;
    }

    /** What may be done about it. */
    public Retry retry() {
        return retry;
    }

    /**
     * Structured detail (the current epoch, the last sequence number, the missing capability), as
     * plain Java values: {@code Map<String, Object>}, {@code List<Object>}, {@code String}, {@code
     * Long}, {@code Double}, {@code Boolean}, or null. Never secrets.
     */
    public Object detail() {
        return detail;
    }

    /** A whole number in the detail, by name. */
    public OptionalLong detailLong(String name) {
        if (detail instanceof Map<?, ?> m && m.get(name) instanceof Long v) {
            return OptionalLong.of(v);
        }
        return OptionalLong.empty();
    }

    /** The HTTP status it came with. */
    public int status() {
        return status;
    }

    /** {@code Retry-After}, when the runtime sent one in seconds. */
    public Optional<Duration> retryAfter() {
        return Optional.ofNullable(retryAfter);
    }
}
