// Generated from crates/syndeo-runtime-core/src/ops.rs and error.rs. Do not
// edit: `SYNDEO_BLESS=1 cargo test -p syndeo-runtime-core` rewrites it, and a
// test fails when it and the tables differ.

package com.sum.syndeo.runtime;

import java.util.List;
import java.util.Objects;

/**
 * An error code. Codes this client does not know still decode, so a newer
 * runtime's errors reach the caller intact; compare with {@link #equals}.
 *
 * @param value the code as the runtime sends it
 */
public record ErrorCode(String value) {
    /** @param value the code as the runtime sends it */
    public ErrorCode {
        Objects.requireNonNull(value, "value");
    }

    /** invalid_request. */
    public static final ErrorCode INVALID_REQUEST = new ErrorCode("invalid_request");

    /** unauthenticated. */
    public static final ErrorCode UNAUTHENTICATED = new ErrorCode("unauthenticated");

    /** forbidden. */
    public static final ErrorCode FORBIDDEN = new ErrorCode("forbidden");

    /** not_found. */
    public static final ErrorCode NOT_FOUND = new ErrorCode("not_found");

    /** control_conflict. */
    public static final ErrorCode CONTROL_CONFLICT = new ErrorCode("control_conflict");

    /** stale_epoch. */
    public static final ErrorCode STALE_EPOCH = new ErrorCode("stale_epoch");

    /** not_controller. */
    public static final ErrorCode NOT_CONTROLLER = new ErrorCode("not_controller");

    /** observation_revoked. */
    public static final ErrorCode OBSERVATION_REVOKED = new ErrorCode("observation_revoked");

    /** stale_element_reference. */
    public static final ErrorCode STALE_ELEMENT_REFERENCE = new ErrorCode("stale_element_reference");

    /** stale_viewport. */
    public static final ErrorCode STALE_VIEWPORT = new ErrorCode("stale_viewport");

    /** element_not_found. */
    public static final ErrorCode ELEMENT_NOT_FOUND = new ErrorCode("element_not_found");

    /** idempotency_key_required. */
    public static final ErrorCode IDEMPOTENCY_KEY_REQUIRED = new ErrorCode("idempotency_key_required");

    /** idempotency_key_reused. */
    public static final ErrorCode IDEMPOTENCY_KEY_REUSED = new ErrorCode("idempotency_key_reused");

    /** operation_in_progress. */
    public static final ErrorCode OPERATION_IN_PROGRESS = new ErrorCode("operation_in_progress");

    /** outcome_unknown. */
    public static final ErrorCode OUTCOME_UNKNOWN = new ErrorCode("outcome_unknown");

    /** unsupported_capability. */
    public static final ErrorCode UNSUPPORTED_CAPABILITY = new ErrorCode("unsupported_capability");

    /** timeout. */
    public static final ErrorCode TIMEOUT = new ErrorCode("timeout");

    /** cancelled. */
    public static final ErrorCode CANCELLED = new ErrorCode("cancelled");

    /** resource_exhausted. */
    public static final ErrorCode RESOURCE_EXHAUSTED = new ErrorCode("resource_exhausted");

    /** rate_limited. */
    public static final ErrorCode RATE_LIMITED = new ErrorCode("rate_limited");

    /** session_unavailable. */
    public static final ErrorCode SESSION_UNAVAILABLE = new ErrorCode("session_unavailable");

    /** state_not_durable. */
    public static final ErrorCode STATE_NOT_DURABLE = new ErrorCode("state_not_durable");

    /** request_timeout. */
    public static final ErrorCode REQUEST_TIMEOUT = new ErrorCode("request_timeout");

    /** destination_refused. */
    public static final ErrorCode DESTINATION_REFUSED = new ErrorCode("destination_refused");

    /** action_failed. */
    public static final ErrorCode ACTION_FAILED = new ErrorCode("action_failed");

    /** internal. */
    public static final ErrorCode INTERNAL = new ErrorCode("internal");

    /** Every code API v1 defines. */
    public static final List<ErrorCode> ALL =
            List.of(
                    INVALID_REQUEST,
                    UNAUTHENTICATED,
                    FORBIDDEN,
                    NOT_FOUND,
                    CONTROL_CONFLICT,
                    STALE_EPOCH,
                    NOT_CONTROLLER,
                    OBSERVATION_REVOKED,
                    STALE_ELEMENT_REFERENCE,
                    STALE_VIEWPORT,
                    ELEMENT_NOT_FOUND,
                    IDEMPOTENCY_KEY_REQUIRED,
                    IDEMPOTENCY_KEY_REUSED,
                    OPERATION_IN_PROGRESS,
                    OUTCOME_UNKNOWN,
                    UNSUPPORTED_CAPABILITY,
                    TIMEOUT,
                    CANCELLED,
                    RESOURCE_EXHAUSTED,
                    RATE_LIMITED,
                    SESSION_UNAVAILABLE,
                    STATE_NOT_DURABLE,
                    REQUEST_TIMEOUT,
                    DESTINATION_REFUSED,
                    ACTION_FAILED,
                    INTERNAL);

    @Override
    public String toString() {
        return value;
    }
}
