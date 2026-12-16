package com.sum.syndeo.runtime;

/** Nothing was sent: the call lacks what the request needs, or asks for what the API refuses. */
public final class NotSentException extends SyndeoException {
    private static final long serialVersionUID = 1L;

    NotSentException(String message) {
        super(message, null);
    }
}
