//! Who is calling, from the credential alone.
//!
//! Bearer tokens (RFC 6750) are opaque random strings. The runtime stores only
//! their SHA-256 and looks the hash up; the tenant, application, actor and
//! scopes come from that record, never from anything else in the request.
//!
//! - Application credentials are provisioned by an operator into a file the
//!   runtime reads (`provision-app` writes it). They act for the application.
//! - Actor tokens are minted by an application for an agent or a person acting
//!   through it, with a subset of its scopes, optionally restricted to some
//!   sessions, and short-lived. The application is the authority on who is a
//!   person: it authenticates its own users, and the runtime never sees their
//!   credentials.

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use syndeo_runtime_core::control::Caller;
use syndeo_runtime_core::error::{ApiError, ErrorCode};
use syndeo_runtime_core::ids::{ActorId, ApplicationId, SessionId, TenantId};
use syndeo_runtime_core::model::{ActorKind, ActorToken, IssueActorToken};

pub const SCOPES: &[&str] = &[
    "runtime:read",
    "sessions:read",
    "sessions:write",
    "browser:navigate",
    "browser:observe",
    "browser:interact",
    "media:view",
    "control",
    "actors:write",
];

/// The most an actor token may live.
pub const MAX_ACTOR_TTL: Duration = Duration::from_secs(12 * 3600);

pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

pub fn new_token(prefix: &str) -> String {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).expect("the operating system's random source");
    format!(
        "{prefix}{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
    )
}

/// One provisioned application, as stored in the operator's file.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AppRecord {
    pub id: ApplicationId,
    pub tenant: TenantId,
    pub token_sha256: String,
    pub scopes: Vec<String>,
}

/// A session quota the operator gave one tenant.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TenantRecord {
    pub id: TenantId,
    pub max_sessions: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppFile {
    pub applications: Vec<AppRecord>,
    /// Tenants with a session quota of their own. Others get the server's
    /// default (`--max-sessions-per-tenant`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tenants: Vec<TenantRecord>,
}

impl AppFile {
    pub fn load(path: &Path) -> anyhow::Result<AppFile> {
        if !path.exists() {
            return Ok(AppFile::default());
        }
        Ok(serde_json::from_slice(&std::fs::read(path)?)?)
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        crate::util::write_atomic(path, &serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }

    /// Every tenant the file names, by an application or a quota.
    pub fn tenant_ids(&self) -> BTreeSet<TenantId> {
        self.applications
            .iter()
            .map(|a| a.tenant.clone())
            .chain(self.tenants.iter().map(|t| t.id.clone()))
            .collect()
    }

    /// Give `tenant` a session quota of its own, replacing any it had.
    pub fn set_tenant_quota(
        &mut self,
        tenant: TenantId,
        max_sessions: usize,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(max_sessions > 0, "a quota is at least one session");
        self.tenants.retain(|t| t.id != tenant);
        self.tenants.push(TenantRecord {
            id: tenant,
            max_sessions,
        });
        Ok(())
    }

    /// Add an application and return its token, shown once.
    pub fn provision(
        &mut self,
        id: ApplicationId,
        tenant: TenantId,
        scopes: Vec<String>,
    ) -> anyhow::Result<String> {
        for s in &scopes {
            anyhow::ensure!(SCOPES.contains(&s.as_str()), "unknown scope {s}");
        }
        anyhow::ensure!(
            !self.applications.iter().any(|a| a.id == id),
            "application {id} exists"
        );
        let token = new_token("sya_");
        self.applications.push(AppRecord {
            id,
            tenant,
            token_sha256: hash_token(&token),
            scopes,
        });
        Ok(token)
    }
}

/// The authenticated caller of one request.
#[derive(Clone, Debug, PartialEq)]
pub struct Principal {
    pub tenant: TenantId,
    pub application: ApplicationId,
    pub caller: Caller,
    pub scopes: BTreeSet<String>,
    pub sessions: Option<BTreeSet<SessionId>>,
    /// The token's hash: what idempotency keys are bound to, and what a
    /// revocation check looks up.
    pub credential: String,
}

impl Principal {
    pub fn may_use(&self, session: &SessionId) -> bool {
        self.sessions.as_ref().is_none_or(|s| s.contains(session))
    }

    pub fn has_scope(&self, scope: &str) -> bool {
        scope.is_empty() || self.scopes.contains(scope)
    }
}

#[derive(Clone, Debug)]
struct ActorRecord {
    tenant: TenantId,
    application: ApplicationId,
    kind: ActorKind,
    actor: ActorId,
    scopes: BTreeSet<String>,
    sessions: Option<BTreeSet<SessionId>>,
    expires: Instant,
}

pub struct Auth {
    apps: HashMap<String, AppRecord>,
    actors: Mutex<HashMap<String, ActorRecord>>,
}

fn unauthenticated() -> ApiError {
    ApiError::new(
        ErrorCode::Unauthenticated,
        "a valid bearer token is required",
    )
}

impl Auth {
    pub fn new(apps: AppFile) -> Auth {
        Auth {
            apps: apps
                .applications
                .into_iter()
                .map(|a| (a.token_sha256.clone(), a))
                .collect(),
            actors: Mutex::new(HashMap::new()),
        }
    }

    /// Resolve an `Authorization` header value.
    pub fn authenticate(&self, header: Option<&str>) -> Result<Principal, ApiError> {
        let token = header
            .and_then(|h| h.strip_prefix("Bearer "))
            .map(str::trim)
            .filter(|t| !t.is_empty() && t.len() <= 256)
            .ok_or_else(unauthenticated)?;
        let hash = hash_token(token);
        if let Some(app) = self.apps.get(&hash) {
            return Ok(Principal {
                tenant: app.tenant.clone(),
                application: app.id.clone(),
                caller: Caller::Application,
                scopes: app.scopes.iter().cloned().collect(),
                sessions: None,
                credential: hash,
            });
        }
        let mut actors = self.actors.lock().unwrap();
        let now = Instant::now();
        actors.retain(|_, r| r.expires > now);
        let r = actors.get(&hash).ok_or_else(unauthenticated)?;
        Ok(Principal {
            tenant: r.tenant.clone(),
            application: r.application.clone(),
            caller: match r.kind {
                ActorKind::Agent => Caller::Agent(r.actor.clone()),
                ActorKind::Human => Caller::Human(r.actor.clone()),
            },
            scopes: r.scopes.clone(),
            sessions: r.sessions.clone(),
            credential: hash,
        })
    }

    /// Whether a credential is still good: checked before each dispatch, so a
    /// revoked or expired token stops an operation part-way.
    pub fn still_valid(&self, principal: &Principal) -> bool {
        if principal.caller == Caller::Application {
            return self.apps.contains_key(&principal.credential);
        }
        self.actors
            .lock()
            .unwrap()
            .get(&principal.credential)
            .is_some_and(|r| r.expires > Instant::now())
    }

    pub fn issue(&self, app: &Principal, req: IssueActorToken) -> Result<ActorToken, ApiError> {
        if app.caller != Caller::Application {
            return Err(ApiError::new(
                ErrorCode::Forbidden,
                "only applications issue actor tokens",
            ));
        }
        let ttl = Duration::from_secs(req.ttl_s as u64);
        if ttl.is_zero() || ttl > MAX_ACTOR_TTL {
            return Err(ApiError::new(
                ErrorCode::InvalidRequest,
                format!("ttl_s must be 1-{}", MAX_ACTOR_TTL.as_secs()),
            ));
        }
        let mut scopes = BTreeSet::new();
        for s in req.scopes {
            if s == "actors:write" || !app.scopes.contains(&s) {
                return Err(ApiError::new(
                    ErrorCode::Forbidden,
                    format!("scope {s} is not the application's to give"),
                ));
            }
            scopes.insert(s);
        }
        let token = new_token(match req.kind {
            ActorKind::Agent => "syg_",
            ActorKind::Human => "syh_",
        });
        self.actors.lock().unwrap().insert(
            hash_token(&token),
            ActorRecord {
                tenant: app.tenant.clone(),
                application: app.application.clone(),
                kind: req.kind,
                actor: req.actor.clone(),
                scopes,
                sessions: req.sessions.map(|s| s.into_iter().collect()),
                expires: Instant::now() + ttl,
            },
        );
        Ok(ActorToken {
            token,
            actor: req.actor,
            kind: req.kind,
            expires_in_s: req.ttl_s,
        })
    }

    /// Revoke every token of `actor` that `app`'s application issued.
    pub fn revoke(&self, app: &Principal, actor: &ActorId) -> u32 {
        let mut actors = self.actors.lock().unwrap();
        let before = actors.len();
        actors.retain(|_, r| {
            !(r.application == app.application && r.tenant == app.tenant && &r.actor == actor)
        });
        (before - actors.len()) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (Auth, String) {
        let mut file = AppFile::default();
        let token = file
            .provision(
                ApplicationId::parse("app_a1").unwrap(),
                TenantId::parse("ten_t1").unwrap(),
                vec![
                    "sessions:write".into(),
                    "browser:interact".into(),
                    "control".into(),
                    "actors:write".into(),
                ],
            )
            .unwrap();
        (Auth::new(file), token)
    }

    #[test]
    fn the_tenant_comes_from_the_token_and_nothing_else() {
        let (auth, token) = setup();
        let p = auth.authenticate(Some(&format!("Bearer {token}"))).unwrap();
        assert_eq!(p.tenant.as_str(), "ten_t1");
        assert_eq!(p.caller, Caller::Application);
        assert!(auth.authenticate(None).is_err());
        assert!(auth.authenticate(Some("Bearer nope")).is_err());
        assert!(auth.authenticate(Some(&token)).is_err(), "scheme required");
    }

    #[test]
    fn actor_tokens_narrow_scope_and_can_be_revoked() {
        let (auth, token) = setup();
        let app = auth.authenticate(Some(&format!("Bearer {token}"))).unwrap();
        let actor = ActorId::parse("act_agent1").unwrap();
        let req = |scopes: Vec<&str>| IssueActorToken {
            kind: ActorKind::Agent,
            actor: actor.clone(),
            scopes: scopes.into_iter().map(String::from).collect(),
            sessions: None,
            ttl_s: 60,
        };
        assert!(
            auth.issue(&app, req(vec!["browser:observe"])).is_err(),
            "not the app's scope"
        );
        assert!(
            auth.issue(&app, req(vec!["actors:write"])).is_err(),
            "no re-delegation"
        );
        let t = auth.issue(&app, req(vec!["browser:interact"])).unwrap();
        let p = auth
            .authenticate(Some(&format!("Bearer {}", t.token)))
            .unwrap();
        assert_eq!(p.caller, Caller::Agent(actor.clone()));
        assert!(auth.still_valid(&p));
        // An agent cannot mint tokens.
        assert!(auth.issue(&p, req(vec!["browser:interact"])).is_err());
        assert_eq!(auth.revoke(&app, &actor), 1);
        assert!(!auth.still_valid(&p));
        assert!(auth
            .authenticate(Some(&format!("Bearer {}", t.token)))
            .is_err());
    }

    #[test]
    fn the_app_file_never_holds_a_token() {
        let mut file = AppFile::default();
        let token = file
            .provision(
                ApplicationId::parse("app_a1").unwrap(),
                TenantId::parse("ten_t1").unwrap(),
                vec![],
            )
            .unwrap();
        let text = serde_json::to_string(&file).unwrap();
        assert!(!text.contains(&token));
        assert!(text.contains(&hash_token(&token)));
        assert!(file
            .provision(
                ApplicationId::parse("app_a2").unwrap(),
                TenantId::parse("ten_t1").unwrap(),
                vec!["root".into()]
            )
            .is_err());
    }
}
