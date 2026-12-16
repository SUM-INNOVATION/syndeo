package com.sum.syndeo.runtime;

/**
 * Why a call failed: the runtime answered with an error ({@link ApiException}), no answer came
 * ({@link TransportException}), an answer could not be read ({@link UnexpectedAnswerException}), or
 * nothing was sent ({@link NotSentException}).
 */
public abstract sealed class SyndeoException extends RuntimeException
        permits ApiException, TransportException, UnexpectedAnswerException, NotSentException {
    private static final long serialVersionUID = 1L;

    SyndeoException(String message, Throwable cause) {
        super(message, cause);
    }
}
