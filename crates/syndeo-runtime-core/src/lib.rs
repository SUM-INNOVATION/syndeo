//! The browser runtime's contracts.
//!
//! Everything here is engine-neutral and transport-neutral: the server, the
//! deterministic mock provider and the SDKs all use these types, so the rules
//! they encode are the same rules everywhere.
//!
//! - [`ids`]: identifiers, the control epoch, document revisions and element
//!   references that go stale with the document they came from.
//! - [`error`]: the error taxonomy every operation answers with, and the retry
//!   rule that goes with each code.
//! - [`ops`]: every operation of API v1 and its rules — principal, scope,
//!   authority, idempotency, timeout, cancellation, retry, audit and the
//!   engine capability it needs — as one table.
//! - [`control`]: who may drive a session, and the fencing that keeps an old
//!   owner's commands from running after the owner changed.
//! - [`idempotency`]: duplicate detection bound to principal, session and the
//!   request's digest, including the "outcome unknown" state.
//! - [`model`]: request and response bodies.

#[cfg(test)]
mod client_tables;
pub mod control;
pub mod error;
pub mod idempotency;
pub mod ids;
pub mod model;
pub mod ops;

/// The API version these types describe. Clients send it; the server refuses a
/// major version it does not speak.
pub const API_VERSION: ApiVersion = ApiVersion { major: 1, minor: 0 };

/// A version of the external API. Minor versions only add.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct ApiVersion {
    pub major: u16,
    pub minor: u16,
}

impl std::fmt::Display for ApiVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}
