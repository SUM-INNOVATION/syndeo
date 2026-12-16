package com.sum.syndeo.runtime;

import java.util.Optional;

/**
 * No answer: the connection failed or was refused (a certificate that does not verify included),
 * the call timed out, or the caller cancelled it. The request may or may not have reached the
 * runtime; {@link #ifNoAnswer()} says what may be done, and a consequential call may be sent again
 * only with {@link #idempotencyKey()} and the same body.
 */
public final class TransportException extends SyndeoException {
    private static final long serialVersionUID = 1L;

    private final Operation operation;
    private final String idempotencyKey;
    private final boolean timedOut;
    private final boolean cancelled;

    TransportException(
            Operation operation,
            String idempotencyKey,
            String why,
            boolean timedOut,
            boolean cancelled,
            Throwable cause) {
        super(
                (operation == null ? "event stream" : operation.wireName())
                        + ": no answer ("
                        + why
                        + "); the request may or may not have reached the runtime",
                cause);
        this.operation = operation;
        this.idempotencyKey = idempotencyKey;
        this.timedOut = timedOut;
        this.cancelled = cancelled;
    }

    /** The operation called; empty for an event stream. */
    public Optional<Operation> operation() {
        return Optional.ofNullable(operation);
    }

    /** The idempotency key the request carried, to send again with; empty if it carried none. */
    public Optional<String> idempotencyKey() {
        return Optional.ofNullable(idempotencyKey);
    }

    /**
     * What may be done now, from the operation's table entry: {@link IfNoAnswer#SAFE} for an
     * event stream.
     */
    public IfNoAnswer ifNoAnswer() {
        return operation == null ? IfNoAnswer.SAFE : operation.ifNoAnswer();
    }

    /** Whether the call's deadline passed, or a stream went silent for too long. */
    public boolean timedOut() {
        return timedOut;
    }

    /** Whether the caller cancelled the call or interrupted its thread. */
    public boolean cancelled() {
        return cancelled;
    }
}
