package com.sum.syndeo.runtime;

/**
 * What a client may do when a call got no answer at all: the connection failed, the call timed
 * out, or the caller cancelled it. The request may or may not have reached the runtime.
 */
public enum IfNoAnswer {
    /** Nothing can have been done twice: send it again. */
    SAFE,
    /**
     * Send it again with the same idempotency key and the same body, and only so: the runtime then
     * answers with what it recorded, or says {@code operation_in_progress} or {@code
     * outcome_unknown}. A new key could act twice.
     */
    SAME_KEY,
    /** Read the session's state first, then decide. */
    CHECK_STATE
}
