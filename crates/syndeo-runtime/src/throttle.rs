//! Per-credential limits: how many requests one credential may have in
//! flight, and how fast it may send them.
//!
//! The rate is a token bucket, the mechanism of RFC 2697's single-rate meter
//! and of most API gateways: a credential may send `burst` requests at once
//! and `rate` a second after that. A request in flight is counted from the
//! moment its credential is authenticated until its response is ready,
//! including the time its body takes to arrive, so one credential cannot
//! hold more than its share of the server reading slow bodies.
//!
//! The key is the credential (its token's hash), not the tenant or the
//! application: an application's agents and people each have a token of
//! their own, and one of them flooding the runtime must not starve the
//! others. What bounds an application as a whole is its tenant's session
//! quota and, above that, the server's connection limit.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The limits every credential is held to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CredentialLimits {
    /// Requests one credential may have in flight at once. Event streams are
    /// not counted: they are long-lived by design, and bounded by their own
    /// single-use tickets.
    pub in_flight: usize,
    /// Requests a second, sustained.
    pub rate: f64,
    /// Requests that may arrive at once after a quiet spell.
    pub burst: f64,
}

/// Why a request was turned away.
#[derive(Debug, PartialEq)]
pub enum Refusal {
    /// The credential already has `in_flight` requests in flight.
    InFlight { max: usize },
    /// The credential's bucket is empty; a token arrives after this long.
    Rate { retry_after: Duration },
}

struct Entry {
    tokens: f64,
    refreshed: Instant,
    in_flight: usize,
}

/// Above this many credentials, idle ones are forgotten as others arrive. An
/// idle credential's bucket is full and it has nothing in flight, so
/// forgetting it changes nothing it is owed.
const PRUNE_ABOVE: usize = 4096;

pub struct Gate {
    limits: CredentialLimits,
    entries: Mutex<HashMap<String, Entry>>,
}

/// A request in flight, counted until it is dropped.
pub struct Ticket {
    gate: Arc<Gate>,
    key: String,
    held: bool,
}

impl Drop for Ticket {
    fn drop(&mut self) {
        if self.held {
            if let Some(e) = self.gate.entries.lock().unwrap().get_mut(&self.key) {
                e.in_flight = e.in_flight.saturating_sub(1);
            }
        }
    }
}

impl Gate {
    pub fn new(limits: CredentialLimits) -> Arc<Gate> {
        Arc::new(Gate {
            limits,
            entries: Mutex::new(HashMap::new()),
        })
    }

    pub fn limits(&self) -> CredentialLimits {
        self.limits
    }

    /// Admit one request from `credential` at `now`. With `hold`, it counts
    /// as in flight until the ticket is dropped. A request refused for being
    /// one too many in flight spends no token.
    pub fn admit(
        self: &Arc<Self>,
        credential: &str,
        now: Instant,
        hold: bool,
    ) -> Result<Ticket, Refusal> {
        let CredentialLimits {
            in_flight,
            rate,
            burst,
        } = self.limits;
        let mut entries = self.entries.lock().unwrap();
        if entries.len() > PRUNE_ABOVE {
            entries.retain(|_, e| {
                let tokens =
                    e.tokens + now.saturating_duration_since(e.refreshed).as_secs_f64() * rate;
                e.in_flight > 0 || tokens < burst
            });
        }
        let e = entries.entry(credential.to_owned()).or_insert(Entry {
            tokens: burst,
            refreshed: now,
            in_flight: 0,
        });
        let elapsed = now.saturating_duration_since(e.refreshed).as_secs_f64();
        e.tokens = (e.tokens + elapsed * rate).min(burst);
        e.refreshed = now;
        if hold && e.in_flight >= in_flight {
            return Err(Refusal::InFlight { max: in_flight });
        }
        if e.tokens < 1.0 {
            return Err(Refusal::Rate {
                retry_after: Duration::from_secs_f64((1.0 - e.tokens) / rate),
            });
        }
        e.tokens -= 1.0;
        if hold {
            e.in_flight += 1;
        }
        Ok(Ticket {
            gate: self.clone(),
            key: credential.to_owned(),
            held: hold,
        })
    }

    #[cfg(test)]
    fn tracked(&self) -> usize {
        self.entries.lock().unwrap().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gate(in_flight: usize, rate: f64, burst: f64) -> Arc<Gate> {
        Gate::new(CredentialLimits {
            in_flight,
            rate,
            burst,
        })
    }

    #[test]
    fn a_burst_is_allowed_then_the_rate_holds_and_says_when_to_retry() {
        let g = gate(100, 2.0, 3.0);
        let t0 = Instant::now();
        let held: Vec<_> = (0..3).map(|_| g.admit("a", t0, false).unwrap()).collect();
        assert_eq!(
            g.admit("a", t0, false).err(),
            Some(Refusal::Rate {
                retry_after: Duration::from_millis(500)
            })
        );
        // Half a second later, exactly one token has arrived.
        let t1 = t0 + Duration::from_millis(500);
        assert!(g.admit("a", t1, false).is_ok());
        assert!(matches!(g.admit("a", t1, false), Err(Refusal::Rate { .. })));
        // Another credential has a bucket of its own.
        assert!(g.admit("b", t1, false).is_ok());
        drop(held);
        // A long quiet spell fills the bucket to the burst and no further.
        let t2 = t1 + Duration::from_secs(3600);
        for _ in 0..3 {
            assert!(g.admit("a", t2, false).is_ok());
        }
        assert!(g.admit("a", t2, false).is_err());
    }

    #[test]
    fn requests_in_flight_are_counted_until_dropped_and_cost_nothing_when_refused() {
        let g = gate(2, 1.0, 3.0);
        let t = Instant::now();
        let one = g.admit("a", t, true).unwrap();
        let two = g.admit("a", t, true).unwrap();
        assert_eq!(
            g.admit("a", t, true).err(),
            Some(Refusal::InFlight { max: 2 })
        );
        // Refused for being in flight, it spent no token: one remains.
        drop(one);
        let three = g.admit("a", t, true).unwrap();
        assert!(matches!(g.admit("a", t, false), Err(Refusal::Rate { .. })));
        // Another credential is not held up by this one's requests.
        assert!(g.admit("b", t, true).is_ok());
        drop((two, three));
        assert!(g.admit("a", t + Duration::from_secs(1), true).is_ok());
    }

    #[test]
    fn idle_credentials_are_forgotten_and_busy_ones_are_not() {
        let g = gate(4, 1.0, 1.0);
        let t = Instant::now();
        let busy = g.admit("busy", t, true).unwrap();
        for i in 0..PRUNE_ABOVE {
            drop(g.admit(&format!("k{i}"), t, false).unwrap());
        }
        // Each of those spent its one token; a second later they are full
        // and idle again, and the next arrival prunes them.
        let later = t + Duration::from_secs(2);
        drop(g.admit("next", later, false).unwrap());
        assert!(g.tracked() <= 3, "{} tracked", g.tracked());
        // The busy credential kept its count: dropping its ticket still
        // returns its place.
        drop(busy);
        assert!(g.admit("busy", later, true).is_ok());
    }
}
