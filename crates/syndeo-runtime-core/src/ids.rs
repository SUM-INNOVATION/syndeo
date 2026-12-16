//! Identifiers.
//!
//! Every identifier a client sees is an opaque, validated string with a type
//! prefix, so a session id can never be passed where a tab id is wanted and a
//! malformed id is refused before it reaches any lookup. Tenant ids are never
//! taken from a client: the server derives the tenant from the credential.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Why an identifier was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid {kind}: {reason}")]
pub struct InvalidId {
    pub kind: &'static str,
    pub reason: &'static str,
}

/// The characters allowed after an id's prefix: lowercase base32 (RFC 4648
/// alphabet, lowercased) and digits, so ids survive URLs and file names.
fn valid_body(body: &str) -> bool {
    !body.is_empty()
        && body.len() <= 64
        && body
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

macro_rules! prefixed_id {
    ($(#[$doc:meta])* $name:ident, $prefix:literal, $kind:literal) => {
        $(#[$doc])*
        #[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            pub const PREFIX: &'static str = $prefix;

            /// Parse an id received from outside.
            pub fn parse(text: &str) -> Result<Self, InvalidId> {
                let body = text.strip_prefix($prefix).ok_or(InvalidId {
                    kind: $kind,
                    reason: concat!("must start with ", $prefix),
                })?;
                if !valid_body(body) {
                    return Err(InvalidId {
                        kind: $kind,
                        reason: "must be 1-64 lowercase letters or digits after the prefix",
                    });
                }
                Ok(Self(text.to_owned()))
            }

            /// Make an id from a freshly generated body (lowercase base32 or
            /// digits). Panics on an invalid body: a generator bug, not input.
            pub fn from_body(body: &str) -> Self {
                assert!(valid_body(body), concat!("generated ", $kind, " body is invalid"));
                Self(format!("{}{}", $prefix, body))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = InvalidId;
            fn try_from(s: String) -> Result<Self, InvalidId> {
                Self::parse(&s)
            }
        }

        impl From<$name> for String {
            fn from(id: $name) -> String {
                id.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

prefixed_id!(
    /// A browser session, owned by one tenant.
    SessionId,
    "ses_",
    "session id"
);
prefixed_id!(
    /// A tab within a session.
    TabId,
    "tab_",
    "tab id"
);
prefixed_id!(
    /// A tenant: the owner of sessions. Derived from credentials, never from a
    /// request body.
    TenantId,
    "ten_",
    "tenant id"
);
prefixed_id!(
    /// An authorized remote application (the holder of an application
    /// credential).
    ApplicationId,
    "app_",
    "application id"
);
prefixed_id!(
    /// An actor acting through an application: an agent or a human.
    ActorId,
    "act_",
    "actor id"
);
prefixed_id!(
    /// A media stream subscription.
    StreamId,
    "str_",
    "stream id"
);

/// The control epoch: a fencing token. It increases on every control
/// transition, and a command carrying an older epoch is refused, so nothing
/// queued under a previous owner can run under the next one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Epoch(pub u64);

impl Epoch {
    pub fn next(self) -> Epoch {
        Epoch(self.0.checked_add(1).expect("control epoch overflow"))
    }
}

impl fmt::Display for Epoch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// The revision of a tab's document. It increases on every navigation and
/// document replacement, and element references carry the revision they were
/// made in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DocRevision(pub u64);

/// A reference to an element, valid only in the document revision it was
/// taken from.
///
/// Rendered as `el_<tab body>_<revision>_<node>`. The node number is the
/// engine's own stable id for the node within the document, never a position
/// in a list, so a reference cannot come to mean a different element in the
/// same document.
#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ElementRef {
    pub tab: TabId,
    pub revision: DocRevision,
    pub node: u64,
}

impl ElementRef {
    pub fn parse(text: &str) -> Result<Self, InvalidId> {
        const BAD: InvalidId = InvalidId {
            kind: "element reference",
            reason: "must look like el_<tab>_<revision>_<node>",
        };
        let rest = text.strip_prefix("el_").ok_or(BAD)?;
        let mut parts = rest.split('_');
        let (Some(tab), Some(rev), Some(node), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(BAD);
        };
        let tab = TabId::parse(&format!("tab_{tab}")).map_err(|_| BAD)?;
        let revision = DocRevision(rev.parse().map_err(|_| BAD)?);
        let node = node.parse().map_err(|_| BAD)?;
        Ok(ElementRef {
            tab,
            revision,
            node,
        })
    }

    /// Whether this reference may be used against `tab` at `current`.
    pub fn check(&self, tab: &TabId, current: DocRevision) -> Result<(), StaleRef> {
        if &self.tab != tab {
            return Err(StaleRef::OtherTab);
        }
        if self.revision != current {
            return Err(StaleRef::OtherDocument {
                taken: self.revision,
                current,
            });
        }
        Ok(())
    }
}

/// Why an element reference may not be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StaleRef {
    OtherTab,
    OtherDocument {
        taken: DocRevision,
        current: DocRevision,
    },
}

impl fmt::Display for ElementRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let body = self
            .tab
            .as_str()
            .strip_prefix(TabId::PREFIX)
            .unwrap_or_default();
        write!(f, "el_{}_{}_{}", body, self.revision.0, self.node)
    }
}

impl fmt::Debug for ElementRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl TryFrom<String> for ElementRef {
    type Error = InvalidId;
    fn try_from(s: String) -> Result<Self, InvalidId> {
        Self::parse(&s)
    }
}

impl From<ElementRef> for String {
    fn from(r: ElementRef) -> String {
        r.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_refuse_wrong_prefix_and_characters() {
        assert!(SessionId::parse("ses_abc123").is_ok());
        assert!(SessionId::parse("tab_abc123").is_err());
        assert!(SessionId::parse("ses_").is_err());
        assert!(SessionId::parse("ses_ABC").is_err());
        assert!(SessionId::parse("ses_a/b").is_err());
        assert!(SessionId::parse("ses_../x").is_err());
        assert!(SessionId::parse(&format!("ses_{}", "a".repeat(65))).is_err());
    }

    #[test]
    fn ids_round_trip_through_json_and_refuse_bad_json() {
        let id = SessionId::parse("ses_7k2q").unwrap();
        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(json, "\"ses_7k2q\"");
        assert_eq!(serde_json::from_str::<SessionId>(&json).unwrap(), id);
        assert!(serde_json::from_str::<SessionId>("\"ten_7k2q\"").is_err());
    }

    #[test]
    fn element_refs_round_trip_and_go_stale_with_their_document() {
        let tab = TabId::parse("tab_x1").unwrap();
        let r = ElementRef {
            tab: tab.clone(),
            revision: DocRevision(3),
            node: 42,
        };
        let text = r.to_string();
        assert_eq!(text, "el_x1_3_42");
        assert_eq!(ElementRef::parse(&text).unwrap(), r);
        assert!(r.check(&tab, DocRevision(3)).is_ok());
        assert_eq!(
            r.check(&tab, DocRevision(4)),
            Err(StaleRef::OtherDocument {
                taken: DocRevision(3),
                current: DocRevision(4)
            })
        );
        let other = TabId::parse("tab_y2").unwrap();
        assert_eq!(r.check(&other, DocRevision(3)), Err(StaleRef::OtherTab));
        for bad in [
            "el_x1_3",
            "el_x1_3_42_9",
            "el_X1_3_42",
            "el_x1_-3_42",
            "x1_3_42",
            "el__3_4",
        ] {
            assert!(ElementRef::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn epochs_only_increase() {
        assert!(Epoch(1).next() > Epoch(1));
    }
}
