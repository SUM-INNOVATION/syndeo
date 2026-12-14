//! Duplicate detection for consequential operations.
//!
//! A key is bound to the principal that sent it, the session it names, and the
//! digest of the request it came with. The rules:
//!
//! - same key, same request, finished: the stored result is returned again and
//!   nothing is executed;
//! - same key, same request, still running: `operation_in_progress`;
//! - same key, different request: `idempotency_key_reused`, never executed;
//! - a request that was running when the runtime stopped is recorded as
//!   `outcome_unknown` on recovery, and stays so: the website may or may not
//!   have seen it, so it is reconciled by observation, not re-run.
//!
//! This gives at-most-once *submission* per key from the runtime's side. It
//! cannot give exactly-once *effects* on a website, and does not claim to.
//!
//! The store is plain data so the server can persist it with the session (and
//! fsync it before executing, see the server), and the mock provider can use
//! it in memory.

use crate::error::{ApiError, ErrorCode};
use crate::ids::SessionId;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// An idempotency key as clients send it: 8 to 128 characters of
/// `[A-Za-z0-9._:-]`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct IdempotencyKey(String);

impl IdempotencyKey {
    pub fn parse(text: &str) -> Result<Self, ApiError> {
        let ok = (8..=128).contains(&text.len())
            && text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'-'));
        if ok {
            Ok(Self(text.to_owned()))
        } else {
            Err(ApiError::new(
                ErrorCode::InvalidRequest,
                "an idempotency key is 8-128 characters of A-Z a-z 0-9 . _ : -",
            ))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for IdempotencyKey {
    type Error = ApiError;
    fn try_from(s: String) -> Result<Self, ApiError> {
        Self::parse(&s)
    }
}

impl From<IdempotencyKey> for String {
    fn from(k: IdempotencyKey) -> String {
        k.0
    }
}

/// The SHA-256 of an operation's name and its canonical JSON body.
/// `serde_json::Value` objects are `BTreeMap`-ordered, so the same request
/// always serializes the same way.
pub fn request_digest(operation: &str, body: &serde_json::Value) -> String {
    let mut h = Sha256::new();
    h.update(operation.as_bytes());
    h.update([0]);
    h.update(serde_json::to_vec(body).expect("a Value always serializes"));
    hex::encode(h.finalize())
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Binding {
    /// The authenticated principal (credential id), never a client claim.
    pub principal: String,
    pub session: Option<SessionId>,
    pub key: IdempotencyKey,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Entry {
    InProgress {
        digest: String,
        started_ms: u64,
    },
    Done {
        digest: String,
        status: u16,
        response: serde_json::Value,
        finished_ms: u64,
    },
    OutcomeUnknown {
        digest: String,
        since_ms: u64,
    },
}

impl Entry {
    fn digest(&self) -> &str {
        match self {
            Entry::InProgress { digest, .. }
            | Entry::Done { digest, .. }
            | Entry::OutcomeUnknown { digest, .. } => digest,
        }
    }
}

/// What to do with a request.
#[derive(Clone, Debug, PartialEq)]
pub enum Admit {
    /// First time: execute it. The entry is now `InProgress`.
    Execute,
    /// Already done: answer with this, execute nothing.
    Replay {
        status: u16,
        response: serde_json::Value,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Store {
    #[serde(with = "as_list")]
    entries: BTreeMap<Binding, Entry>,
    /// The most entries kept; the oldest finished ones go first.
    #[serde(default = "default_capacity")]
    capacity: usize,
}

fn default_capacity() -> usize {
    10_000
}

impl Store {
    pub fn new(capacity: usize) -> Self {
        Store {
            entries: BTreeMap::new(),
            capacity: capacity.max(1),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, binding: &Binding) -> Option<&Entry> {
        self.entries.get(binding)
    }

    /// Decide what to do with a keyed request. On `Execute` the caller must
    /// persist the store before executing, so that a crash in between is
    /// remembered as `outcome_unknown` rather than forgotten.
    pub fn admit(
        &mut self,
        binding: Binding,
        digest: &str,
        now_ms: u64,
    ) -> Result<Admit, ApiError> {
        match self.entries.get(&binding) {
            Some(entry) if entry.digest() != digest => Err(ApiError::new(
                ErrorCode::IdempotencyKeyReused,
                "this idempotency key was used with a different request",
            )),
            Some(Entry::InProgress { .. }) => Err(ApiError::new(
                ErrorCode::OperationInProgress,
                "this request is still running",
            )),
            Some(Entry::Done { status, response, .. }) => Ok(Admit::Replay {
                status: *status,
                response: response.clone(),
            }),
            Some(Entry::OutcomeUnknown { .. }) => Err(ApiError::new(
                ErrorCode::OutcomeUnknown,
                "this request was running when the runtime stopped; its effect is unknown — observe the page before deciding what to do",
            )),
            None => {
                self.evict_if_full();
                self.entries.insert(
                    binding,
                    Entry::InProgress {
                        digest: digest.to_owned(),
                        started_ms: now_ms,
                    },
                );
                Ok(Admit::Execute)
            }
        }
    }

    /// Record the result of an executed request.
    pub fn finish(
        &mut self,
        binding: &Binding,
        status: u16,
        response: serde_json::Value,
        now_ms: u64,
    ) {
        if let Some(entry) = self.entries.get_mut(binding) {
            let digest = entry.digest().to_owned();
            *entry = Entry::Done {
                digest,
                status,
                response,
                finished_ms: now_ms,
            };
        }
    }

    /// Record that a request may have taken effect without a known result
    /// (engine disconnected mid-action, cancellation after dispatch).
    pub fn mark_unknown(&mut self, binding: &Binding, now_ms: u64) {
        if let Some(entry) = self.entries.get_mut(binding) {
            let digest = entry.digest().to_owned();
            *entry = Entry::OutcomeUnknown {
                digest,
                since_ms: now_ms,
            };
        }
    }

    /// Forget a request that provably did nothing (refused before dispatch),
    /// so the same key may be used again.
    pub fn abandon(&mut self, binding: &Binding) {
        if matches!(self.entries.get(binding), Some(Entry::InProgress { .. })) {
            self.entries.remove(binding);
        }
    }

    /// After a restart: everything that was running is now of unknown
    /// outcome.
    pub fn recover(&mut self, now_ms: u64) -> usize {
        let mut n = 0;
        for entry in self.entries.values_mut() {
            if let Entry::InProgress { digest, .. } = entry {
                *entry = Entry::OutcomeUnknown {
                    digest: digest.clone(),
                    since_ms: now_ms,
                };
                n += 1;
            }
        }
        n
    }

    /// Drop finished entries older than `ttl_ms`. Unknown outcomes are kept
    /// for the same time, so a client retrying late still hears "unknown".
    pub fn expire(&mut self, now_ms: u64, ttl_ms: u64) {
        self.entries.retain(|_, e| match e {
            Entry::InProgress { .. } => true,
            Entry::Done { finished_ms, .. } => now_ms.saturating_sub(*finished_ms) < ttl_ms,
            Entry::OutcomeUnknown { since_ms, .. } => now_ms.saturating_sub(*since_ms) < ttl_ms,
        });
    }

    fn evict_if_full(&mut self) {
        while self.entries.len() >= self.capacity {
            let oldest = self
                .entries
                .iter()
                .filter_map(|(b, e)| match e {
                    Entry::Done { finished_ms, .. } => Some((*finished_ms, b.clone())),
                    _ => None,
                })
                .min();
            match oldest {
                Some((_, b)) => {
                    self.entries.remove(&b);
                }
                // Only running or unknown entries: keep them all rather than
                // forget something whose effect is not settled.
                None => break,
            }
        }
    }
}

/// JSON object keys must be strings, so the map is persisted as a list of
/// pairs.
mod as_list {
    use super::{Binding, Entry};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;

    pub fn serialize<S: Serializer>(
        map: &BTreeMap<Binding, Entry>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        let list: Vec<(&Binding, &Entry)> = map.iter().collect();
        list.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<BTreeMap<Binding, Entry>, D::Error> {
        let list: Vec<(Binding, Entry)> = Vec::deserialize(d)?;
        Ok(list.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn binding(principal: &str, key: &str) -> Binding {
        Binding {
            principal: principal.into(),
            session: Some(SessionId::parse("ses_s1").unwrap()),
            key: IdempotencyKey::parse(key).unwrap(),
        }
    }

    #[test]
    fn a_finished_request_replays_and_executes_nothing() {
        let mut s = Store::new(100);
        let b = binding("p1", "click-0001");
        let d = request_digest("click", &json!({"element": "el_t1_1_5"}));
        assert_eq!(s.admit(b.clone(), &d, 1).unwrap(), Admit::Execute);
        assert_eq!(
            s.admit(b.clone(), &d, 2).unwrap_err().code,
            ErrorCode::OperationInProgress
        );
        s.finish(&b, 200, json!({"clicked": true}), 3);
        assert_eq!(
            s.admit(b.clone(), &d, 4).unwrap(),
            Admit::Replay {
                status: 200,
                response: json!({"clicked": true})
            }
        );
    }

    #[test]
    fn a_key_reused_with_another_request_is_refused() {
        let mut s = Store::new(100);
        let b = binding("p1", "click-0001");
        let d1 = request_digest("click", &json!({"element": "el_t1_1_5"}));
        let d2 = request_digest("click", &json!({"element": "el_t1_1_6"}));
        s.admit(b.clone(), &d1, 1).unwrap();
        s.finish(&b, 200, json!({}), 2);
        assert_eq!(
            s.admit(b, &d2, 3).unwrap_err().code,
            ErrorCode::IdempotencyKeyReused
        );
    }

    #[test]
    fn keys_are_bound_to_their_principal_and_session() {
        let mut s = Store::new(100);
        let d = request_digest("type", &json!({"text": "x"}));
        s.admit(binding("p1", "type-00001"), &d, 1).unwrap();
        // Another principal with the same key is a different request.
        assert_eq!(
            s.admit(binding("p2", "type-00001"), &d, 1).unwrap(),
            Admit::Execute
        );
        let mut other_session = binding("p1", "type-00001");
        other_session.session = Some(SessionId::parse("ses_s2").unwrap());
        assert_eq!(s.admit(other_session, &d, 1).unwrap(), Admit::Execute);
    }

    #[test]
    fn a_restart_turns_running_requests_into_unknown_outcomes_for_good() {
        let mut s = Store::new(100);
        let b = binding("p1", "submit-0001");
        let d = request_digest("click", &json!({"element": "el_t1_1_9"}));
        s.admit(b.clone(), &d, 1).unwrap();
        let persisted = serde_json::to_string(&s).unwrap();
        let mut s: Store = serde_json::from_str(&persisted).unwrap();
        assert_eq!(s.recover(5), 1);
        for _ in 0..3 {
            assert_eq!(
                s.admit(b.clone(), &d, 6).unwrap_err().code,
                ErrorCode::OutcomeUnknown
            );
        }
    }

    #[test]
    fn eviction_never_forgets_unsettled_requests() {
        let mut s = Store::new(2);
        let d = request_digest("click", &json!({}));
        s.admit(binding("p", "aaaaaaaa1"), &d, 1).unwrap();
        s.admit(binding("p", "aaaaaaaa2"), &d, 1).unwrap();
        s.admit(binding("p", "aaaaaaaa3"), &d, 1).unwrap();
        assert_eq!(s.len(), 3, "running entries are not evicted");
        s.finish(&binding("p", "aaaaaaaa1"), 200, json!({}), 2);
        s.admit(binding("p", "aaaaaaaa4"), &d, 3).unwrap();
        assert!(
            s.get(&binding("p", "aaaaaaaa1")).is_none(),
            "the finished one went"
        );
    }

    #[test]
    fn keys_are_validated() {
        assert!(IdempotencyKey::parse("short").is_err());
        assert!(IdempotencyKey::parse("has space here").is_err());
        assert!(IdempotencyKey::parse(&"k".repeat(129)).is_err());
        assert!(IdempotencyKey::parse("order-2026-12-13:42").is_ok());
    }
}
