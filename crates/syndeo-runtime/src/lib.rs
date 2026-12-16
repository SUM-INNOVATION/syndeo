//! The Syndeo browser runtime: isolated browser sessions behind a versioned
//! API, with exclusive human/agent control, private mode, and a per-session
//! egress policy. The only engine today is the deterministic mock; no real
//! browser backend is permitted yet (ADR 0005).
//!
//! The contracts (operations, errors, control, idempotency) live in
//! `syndeo-runtime-core`; this crate carries them out.

pub mod audit;
pub mod auth;
pub mod egress;
pub mod engine;
pub mod mock;
pub mod netns;
pub mod procs;
pub mod runtime;
pub mod server;
pub mod synthetic;
pub mod throttle;
pub mod util;
