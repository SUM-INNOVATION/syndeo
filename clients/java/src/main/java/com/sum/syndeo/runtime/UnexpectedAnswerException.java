package com.sum.syndeo.runtime;

/**
 * An answer this client could not read. The runtime did answer, so the request arrived; for a
 * consequential call, read the session's state before acting again.
 */
public final class UnexpectedAnswerException extends SyndeoException {
    private static final long serialVersionUID = 1L;

    UnexpectedAnswerException(String message, Throwable cause) {
        super(message, cause);
    }
}
