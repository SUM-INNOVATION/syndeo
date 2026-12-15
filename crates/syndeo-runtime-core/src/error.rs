//! The error taxonomy.
//!
//! Every failure is one of these codes, and every code carries a retry rule, so
//! a client never has to guess whether trying again could act twice.

use serde::{Deserialize, Serialize};
use std::fmt;

/// What a client may do after an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Retry {
    /// Nothing happened; the same request may be sent again (for a keyed
    /// operation, with the same idempotency key).
    Safe,
    /// Retry only after the condition changes (backoff, quota, new control
    /// epoch, new element reference). Sending the identical request again
    /// will fail the same way.
    AfterChange,
    /// Do not retry. Either the request is wrong or retrying could repeat an
    /// effect that may already have happened.
    Never,
    /// The effect may or may not have happened. Observe the page and
    /// reconcile before deciding; never retry blindly.
    Reconcile,
}

/// Every error code the API returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    InvalidRequest,
    Unauthenticated,
    /// The credential is valid but lacks the scope, or the actor kind may not
    /// perform this operation.
    Forbidden,
    /// Not found — also what another tenant's session looks like, so that
    /// existence is not disclosed.
    NotFound,
    /// The operation is not legal in the session's current control state.
    ControlConflict,
    /// The request carried an older control epoch than the session's.
    StaleEpoch,
    /// The caller does not hold input authority.
    NotController,
    /// Observation is revoked for this caller (private mode, or not yet
    /// re-authorized after it).
    ObservationRevoked,
    /// The element reference belongs to an earlier document or another tab.
    StaleElementReference,
    /// Remote input was aimed at a frame of a different viewport size or
    /// scale than the page now has.
    StaleViewport,
    ElementNotFound,
    IdempotencyKeyRequired,
    /// The idempotency key was used before with a different request.
    IdempotencyKeyReused,
    /// The same keyed request is still executing.
    OperationInProgress,
    /// The operation may have taken effect; its result is unknown.
    OutcomeUnknown,
    /// The engine or deployment does not support this capability.
    UnsupportedCapability,
    Timeout,
    Cancelled,
    /// A quota or resource limit was reached (sessions, memory, storage).
    ResourceExhausted,
    RateLimited,
    /// The session's browser is not running (closed, suspended, restarting).
    SessionUnavailable,
    /// The runtime could not record the session's state durably, so it
    /// refused to act: nothing was sent to the browser. Retry the same request
    /// (same idempotency key) after a backoff.
    StateNotDurable,
    /// The request's body did not arrive in time: the server stopped reading
    /// it and closed the connection. Nothing was executed.
    RequestTimeout,
    /// The destination is refused by the session's network policy.
    DestinationRefused,
    /// The page refused or failed the action (e.g. the element is disabled).
    ActionFailed,
    Internal,
}

impl ErrorCode {
    pub fn retry(self) -> Retry {
        use ErrorCode::*;
        match self {
            InvalidRequest
            | Forbidden
            | NotFound
            | IdempotencyKeyRequired
            | IdempotencyKeyReused
            | UnsupportedCapability
            | DestinationRefused
            | Unauthenticated => Retry::Never,
            ControlConflict
            | StaleEpoch
            | NotController
            | ObservationRevoked
            | StaleElementReference
            | StaleViewport
            | ElementNotFound
            | ResourceExhausted
            | RateLimited
            | SessionUnavailable
            | ActionFailed => Retry::AfterChange,
            OperationInProgress | StateNotDurable | RequestTimeout | Internal => Retry::Safe,
            OutcomeUnknown | Timeout | Cancelled => Retry::Reconcile,
        }
    }

    /// The HTTP status the server answers with.
    pub fn http_status(self) -> u16 {
        use ErrorCode::*;
        match self {
            InvalidRequest | IdempotencyKeyRequired | StaleElementReference => 400,
            Unauthenticated => 401,
            Forbidden | ObservationRevoked | DestinationRefused => 403,
            NotFound | ElementNotFound => 404,
            ControlConflict | StaleEpoch | NotController | IdempotencyKeyReused
            | OperationInProgress | StaleViewport => 409,
            RequestTimeout => 408,
            ActionFailed => 422,
            RateLimited => 429,
            UnsupportedCapability => 501,
            SessionUnavailable | ResourceExhausted | StateNotDurable => 503,
            Timeout => 504,
            OutcomeUnknown | Cancelled | Internal => 500,
        }
    }

    pub fn as_str(self) -> &'static str {
        // The serde name, without going through serde.
        use ErrorCode::*;
        match self {
            InvalidRequest => "invalid_request",
            Unauthenticated => "unauthenticated",
            Forbidden => "forbidden",
            NotFound => "not_found",
            ControlConflict => "control_conflict",
            StaleEpoch => "stale_epoch",
            NotController => "not_controller",
            ObservationRevoked => "observation_revoked",
            StaleElementReference => "stale_element_reference",
            StaleViewport => "stale_viewport",
            ElementNotFound => "element_not_found",
            IdempotencyKeyRequired => "idempotency_key_required",
            IdempotencyKeyReused => "idempotency_key_reused",
            OperationInProgress => "operation_in_progress",
            OutcomeUnknown => "outcome_unknown",
            UnsupportedCapability => "unsupported_capability",
            Timeout => "timeout",
            Cancelled => "cancelled",
            ResourceExhausted => "resource_exhausted",
            RateLimited => "rate_limited",
            SessionUnavailable => "session_unavailable",
            StateNotDurable => "state_not_durable",
            RequestTimeout => "request_timeout",
            DestinationRefused => "destination_refused",
            ActionFailed => "action_failed",
            Internal => "internal",
        }
    }

    pub const ALL: &'static [ErrorCode] = &[
        ErrorCode::InvalidRequest,
        ErrorCode::Unauthenticated,
        ErrorCode::Forbidden,
        ErrorCode::NotFound,
        ErrorCode::ControlConflict,
        ErrorCode::StaleEpoch,
        ErrorCode::NotController,
        ErrorCode::ObservationRevoked,
        ErrorCode::StaleElementReference,
        ErrorCode::StaleViewport,
        ErrorCode::ElementNotFound,
        ErrorCode::IdempotencyKeyRequired,
        ErrorCode::IdempotencyKeyReused,
        ErrorCode::OperationInProgress,
        ErrorCode::OutcomeUnknown,
        ErrorCode::UnsupportedCapability,
        ErrorCode::Timeout,
        ErrorCode::Cancelled,
        ErrorCode::ResourceExhausted,
        ErrorCode::RateLimited,
        ErrorCode::SessionUnavailable,
        ErrorCode::StateNotDurable,
        ErrorCode::RequestTimeout,
        ErrorCode::DestinationRefused,
        ErrorCode::ActionFailed,
        ErrorCode::Internal,
    ];
}

/// The error table in `docs/runtime/api.md`.
pub fn render_markdown() -> String {
    let mut out = String::from("| Code | HTTP | Retry |\n|---|---|---|\n");
    for code in ErrorCode::ALL {
        let retry = match code.retry() {
            Retry::Safe => "safe",
            Retry::AfterChange => "after_change",
            Retry::Never => "never",
            Retry::Reconcile => "reconcile",
        };
        out.push_str(&format!(
            "| `{}` | {} | {} |\n",
            code.as_str(),
            code.http_status(),
            retry
        ));
    }
    out
}

/// An error as the API returns it. `message` is for people and never holds
/// page content, field values or credentials.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, thiserror::Error)]
pub struct ApiError {
    pub code: ErrorCode,
    pub message: String,
    pub retry: Retry,
    /// Structured detail (current epoch, current document revision, the
    /// capability missing). Never secrets.
    #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
    pub detail: serde_json::Value,
}

impl ApiError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        ApiError {
            code,
            message: message.into(),
            retry: code.retry(),
            detail: serde_json::Value::Null,
        }
    }

    pub fn with_detail(mut self, detail: serde_json::Value) -> Self {
        self.detail = detail;
        self
    }

    pub fn unsupported(capability: &str) -> Self {
        ApiError::new(
            ErrorCode::UnsupportedCapability,
            format!("this runtime does not support {capability}"),
        )
        .with_detail(serde_json::json!({ "capability": capability }))
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code.as_str(), self.message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serde_names_match_as_str() {
        for code in ErrorCode::ALL {
            let json = serde_json::to_value(code).unwrap();
            assert_eq!(json, serde_json::Value::String(code.as_str().into()));
        }
    }

    #[test]
    fn outcome_unknown_is_never_blindly_retryable() {
        assert_eq!(ErrorCode::OutcomeUnknown.retry(), Retry::Reconcile);
        assert_eq!(ErrorCode::Timeout.retry(), Retry::Reconcile);
        assert_ne!(ErrorCode::IdempotencyKeyReused.retry(), Retry::Safe);
    }
}
