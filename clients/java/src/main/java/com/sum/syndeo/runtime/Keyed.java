package com.sum.syndeo.runtime;

/** Whether an operation takes an {@code Idempotency-Key}. */
public enum Keyed {
    /** No side effects; no key. */
    NO,
    /** A key is accepted and honoured. */
    OPTIONAL,
    /** Consequential: refused without a key. The client sends a fresh one unless given one. */
    REQUIRED
}
