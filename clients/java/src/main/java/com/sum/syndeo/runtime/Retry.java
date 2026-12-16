package com.sum.syndeo.runtime;

import java.util.Objects;

/**
 * What to do about an error, as the runtime says in each one. Decide by this, never by the HTTP
 * status alone. Rules this client does not know still decode.
 *
 * @param value the rule as the runtime sends it
 */
public record Retry(String value) {
    /** @param value the rule as the runtime sends it */
    public Retry {
        Objects.requireNonNull(value, "value");
    }

    /** Nothing happened: the same request may be sent again (with the same idempotency key). */
    public static final Retry SAFE = new Retry("safe");

    /**
     * The same request fails until something changes: a new control epoch, a new element
     * reference, a backoff.
     */
    public static final Retry AFTER_CHANGE = new Retry("after_change");

    /** The request is wrong, or retrying could act twice. */
    public static final Retry NEVER = new Retry("never");

    /** The effect may have happened: observe the page and reconcile before deciding. */
    public static final Retry RECONCILE = new Retry("reconcile");

    @Override
    public String toString() {
        return value;
    }
}
