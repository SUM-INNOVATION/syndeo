//! A Rust client for the Syndeo browser runtime, API v1.
//!
//! Every operation is reachable through [`Client::call`], which takes the
//! operation's name from the table in `syndeo-runtime-core` — so the client
//! cannot drift from the server's routes. Typed helpers cover the common
//! flow. Consequential calls get a fresh idempotency key unless the caller
//! passes one; to retry safely after a lost answer, pass the same key again.

use bytes::Bytes;
use futures::Stream;
use http_body_util::{BodyExt, Full};
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use rustls_platform_verifier::BuilderVerifierExt;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use syndeo_runtime_core::error::{ApiError, ErrorCode};
use syndeo_runtime_core::ids::{ActorId, ElementRef, Epoch, SessionId};
use syndeo_runtime_core::model::*;
use syndeo_runtime_core::ops::{self, Keyed};

pub mod viewer;

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    /// The runtime answered with an error.
    #[error("{0}")]
    Api(ApiError),
    /// No answer: the request may or may not have arrived.
    #[error("transport: {0}")]
    Transport(String),
    #[error("unexpected answer: {0}")]
    Decode(String),
    #[error("no operation {0} in API v1")]
    UnknownOperation(String),
    /// Nothing was sent: the client lacks what the request needs.
    #[error("not ready: {0}")]
    NotReady(&'static str),
}

impl ClientError {
    pub fn code(&self) -> Option<ErrorCode> {
        match self {
            ClientError::Api(e) => Some(e.code),
            _ => None,
        }
    }
}

pub type Result<T> = std::result::Result<T, ClientError>;

/// An answer: status, body, and the session's control epoch if reported.
#[derive(Debug, Clone)]
pub struct Answer {
    pub status: u16,
    pub body: Value,
    pub epoch: Option<Epoch>,
}

impl Answer {
    pub fn into<T: DeserializeOwned>(self) -> Result<T> {
        serde_json::from_value(self.body).map_err(|e| ClientError::Decode(e.to_string()))
    }
}

type Http =
    hyper_util::client::legacy::Client<hyper_rustls::HttpsConnector<HttpConnector>, Full<Bytes>>;

#[derive(Clone)]
pub struct Client {
    base: String,
    token: String,
    /// Request/response calls, over pooled keep-alive connections.
    http: Http,
    /// Event streams. A stream holds its connection for as long as it is
    /// open, so it must never share the request pool: a request queued
    /// behind an endless response would wait forever. This client keeps no
    /// idle connections, so each stream gets a connection of its own and
    /// gives it up when it ends.
    streams: Http,
}

pub fn new_idempotency_key() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("the operating system's random source");
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("k-{hex}")
}

fn install_provider() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

impl Client {
    /// A client verifying the server with the operating system's verifier.
    pub fn new(base: &str, token: &str) -> Result<Client> {
        install_provider();
        let tls = rustls::ClientConfig::builder()
            .with_platform_verifier()
            .map_err(|e| ClientError::Transport(e.to_string()))?
            .with_no_client_auth();
        Ok(Self::with_tls(base, token, tls))
    }

    /// A client trusting exactly the CA certificates in `ca_pem` — for a
    /// deployment with its own CA, and for tests. Verification stays on.
    pub fn with_ca(base: &str, token: &str, ca_pem: &[u8]) -> Result<Client> {
        install_provider();
        let mut roots = rustls::RootCertStore::empty();
        for cert in rustls_pemfile::certs(&mut &ca_pem[..]) {
            let cert = cert.map_err(|e| ClientError::Transport(e.to_string()))?;
            roots
                .add(cert)
                .map_err(|e| ClientError::Transport(e.to_string()))?;
        }
        let tls = rustls::ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        Ok(Self::with_tls(base, token, tls))
    }

    fn with_tls(base: &str, token: &str, tls: rustls::ClientConfig) -> Client {
        let connector = hyper_rustls::HttpsConnectorBuilder::new()
            .with_tls_config(tls)
            .https_or_http()
            .enable_http1()
            .build();
        Client {
            base: base.trim_end_matches('/').to_owned(),
            token: token.to_owned(),
            http: hyper_util::client::legacy::Client::builder(TokioExecutor::new())
                .build(connector.clone()),
            streams: hyper_util::client::legacy::Client::builder(TokioExecutor::new())
                .pool_max_idle_per_host(0)
                .build(connector),
        }
    }

    /// The same credential, another address (a restarted runtime).
    pub fn with_base(&self, base: &str) -> Client {
        Client {
            base: base.trim_end_matches('/').to_owned(),
            ..self.clone()
        }
    }

    /// The same server, another credential.
    pub fn as_token(&self, token: &str) -> Client {
        Client {
            token: token.to_owned(),
            ..self.clone()
        }
    }

    /// Call any operation by name. `ids` fill the path template; a
    /// consequential operation gets a fresh key unless `key` is given.
    pub async fn call(
        &self,
        op: &str,
        ids: &[(&str, &str)],
        body: Option<Value>,
        key: Option<&str>,
    ) -> Result<Answer> {
        let spec = ops::by_name(op).ok_or_else(|| ClientError::UnknownOperation(op.to_owned()))?;
        let mut path = spec.path.to_owned();
        for (name, value) in ids {
            path = path.replace(&format!("{{{name}}}"), value);
        }
        if path.contains('{') {
            return Err(ClientError::Decode(format!(
                "{op}: missing identifier in {path}"
            )));
        }
        let fresh;
        let key = match (key, spec.keyed) {
            (Some(k), _) => Some(k),
            (None, Keyed::Required) => {
                fresh = new_idempotency_key();
                Some(fresh.as_str())
            }
            _ => None,
        };
        self.raw(spec.method, &path, body, key).await
    }

    pub async fn raw(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
        key: Option<&str>,
    ) -> Result<Answer> {
        let mut req = http::Request::builder()
            .method(method)
            .uri(format!("{}{}", self.base, path))
            .header("authorization", format!("Bearer {}", self.token));
        if body.is_some() {
            req = req.header("content-type", "application/json");
        }
        if let Some(k) = key {
            req = req.header("idempotency-key", k);
        }
        let bytes = body
            .map(|b| Bytes::from(serde_json::to_vec(&b).unwrap()))
            .unwrap_or_default();
        let req = req
            .body(Full::new(bytes))
            .map_err(|e| ClientError::Transport(e.to_string()))?;
        let resp = self
            .http
            .request(req)
            .await
            .map_err(|e| ClientError::Transport(e.to_string()))?;
        let status = resp.status().as_u16();
        let epoch = resp
            .headers()
            .get("syndeo-control-epoch")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse().ok())
            .map(Epoch);
        let bytes = resp
            .into_body()
            .collect()
            .await
            .map_err(|e| ClientError::Transport(e.to_string()))?
            .to_bytes();
        let body: Value = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).map_err(|e| ClientError::Decode(e.to_string()))?
        };
        if status >= 400 {
            let err: ApiError = serde_json::from_value(body.clone())
                .map_err(|_| ClientError::Decode(format!("status {status}: {body}")))?;
            return Err(ClientError::Api(err));
        }
        Ok(Answer {
            status,
            body,
            epoch,
        })
    }

    async fn s<T: DeserializeOwned>(
        &self,
        op: &str,
        session: &SessionId,
        body: Option<Value>,
    ) -> Result<T> {
        self.call(op, &[("session", session.as_str())], body, None)
            .await?
            .into()
    }

    // ------------------------------------------------------------ typed helpers

    pub async fn capabilities(&self) -> Result<Capabilities> {
        self.call("capabilities", &[], None, None).await?.into()
    }

    pub async fn issue_actor_token(&self, req: &IssueActorToken) -> Result<ActorToken> {
        self.call("issue_actor_token", &[], Some(json!(req)), None)
            .await?
            .into()
    }

    pub async fn create_session(&self, req: &CreateSession) -> Result<SessionInfo> {
        self.call("create_session", &[], Some(json!(req)), None)
            .await?
            .into()
    }

    pub async fn get_session(&self, s: &SessionId) -> Result<SessionInfo> {
        self.s("get_session", s, None).await
    }

    pub async fn delete_session(&self, s: &SessionId) -> Result<DeletionReport> {
        self.s("delete_session", s, None).await
    }

    pub async fn navigate(
        &self,
        s: &SessionId,
        epoch: Epoch,
        url: &str,
    ) -> Result<NavigationResult> {
        self.s("navigate", s, Some(json!({"epoch": epoch, "url": url})))
            .await
    }

    pub async fn page_state(&self, s: &SessionId) -> Result<PageState> {
        self.s("get_page_state", s, None).await
    }

    pub async fn observe(&self, s: &SessionId) -> Result<Observation> {
        self.s("observe_page", s, Some(json!({}))).await
    }

    pub async fn fields(&self, s: &SessionId) -> Result<FieldList> {
        self.s("inspect_fields", s, None).await
    }

    pub async fn text(&self, s: &SessionId) -> Result<VisibleText> {
        self.s("get_visible_text", s, None).await
    }

    pub async fn find(&self, s: &SessionId, locator: Locator) -> Result<ElementList> {
        self.s("inspect_elements", s, Some(json!({"locator": locator})))
            .await
    }

    pub async fn type_text(
        &self,
        s: &SessionId,
        epoch: Epoch,
        element: &ElementRef,
        text: &str,
        replace: bool,
    ) -> Result<ActionResult> {
        self.s(
            "type",
            s,
            Some(json!({"epoch": epoch, "element": element, "text": text, "replace": replace})),
        )
        .await
    }

    pub async fn click(
        &self,
        s: &SessionId,
        epoch: Epoch,
        element: &ElementRef,
    ) -> Result<ActionResult> {
        self.s(
            "click",
            s,
            Some(json!({"epoch": epoch, "element": element})),
        )
        .await
    }

    pub async fn check(
        &self,
        s: &SessionId,
        epoch: Epoch,
        element: &ElementRef,
    ) -> Result<ActionResult> {
        self.s(
            "check",
            s,
            Some(json!({"epoch": epoch, "element": element})),
        )
        .await
    }

    pub async fn select(
        &self,
        s: &SessionId,
        epoch: Epoch,
        element: &ElementRef,
        option: OptionChoice,
    ) -> Result<ActionResult> {
        self.s(
            "select",
            s,
            Some(json!({"epoch": epoch, "element": element, "option": option})),
        )
        .await
    }

    pub async fn read_field(&self, s: &SessionId, element: &ElementRef) -> Result<FieldInfo> {
        self.s("read_field", s, Some(json!({"element": element})))
            .await
    }

    pub async fn verify_field(
        &self,
        s: &SessionId,
        element: &ElementRef,
        expected: FieldValue,
    ) -> Result<FieldVerification> {
        self.s(
            "verify_field",
            s,
            Some(json!({"element": element, "expected": expected})),
        )
        .await
    }

    pub async fn request_control(
        &self,
        s: &SessionId,
        req: RequestControl,
    ) -> Result<ControlChange> {
        self.s("request_control", s, Some(json!(req))).await
    }

    pub async fn transfer_control(
        &self,
        s: &SessionId,
        req: TransferControl,
    ) -> Result<ControlChange> {
        self.s("transfer_control", s, Some(json!(req))).await
    }

    pub async fn assign(&self, s: &SessionId, agent: &ActorId) -> Result<ControlChange> {
        self.transfer_control(
            s,
            TransferControl::Assign {
                agent: agent.clone(),
            },
        )
        .await
    }

    pub async fn release_control(&self, s: &SessionId) -> Result<ControlChange> {
        self.s("release_control", s, None).await
    }

    pub async fn pause(&self, s: &SessionId) -> Result<ControlChange> {
        self.s("pause_execution", s, None).await
    }

    pub async fn enter_private(&self, s: &SessionId) -> Result<ControlChange> {
        self.s("enter_private_mode", s, None).await
    }

    pub async fn exit_private(&self, s: &SessionId) -> Result<ControlChange> {
        self.s("exit_private_mode", s, None).await
    }

    pub async fn allow_agent_observation(&self, s: &SessionId) -> Result<ControlChange> {
        self.s("allow_agent_observation", s, None).await
    }

    pub async fn start_stream(&self, s: &SessionId, max_fps: u8) -> Result<StreamTicket> {
        self.s("start_stream", s, Some(json!({"max_fps": max_fps})))
            .await
    }

    pub async fn pointer(
        &self,
        s: &SessionId,
        epoch: Epoch,
        viewport_revision: u64,
        seq: u64,
        events: Vec<PointerEvent>,
    ) -> Result<InputAccepted> {
        self.s(
            "send_pointer_input",
            s,
            Some(json!({
                "epoch": epoch,
                "viewport_revision": viewport_revision,
                "seq": seq,
                "events": events,
            })),
        )
        .await
    }

    pub async fn keyboard(
        &self,
        s: &SessionId,
        epoch: Epoch,
        seq: u64,
        events: Vec<KeyEvent>,
    ) -> Result<InputAccepted> {
        self.s(
            "send_keyboard_input",
            s,
            Some(json!({"epoch": epoch, "seq": seq, "events": events})),
        )
        .await
    }

    /// Open a stream's events. Each item is one server-sent event.
    pub async fn events(
        &self,
        events_path: &str,
    ) -> Result<impl Stream<Item = Result<StreamMessage>>> {
        let req = http::Request::builder()
            .method("GET")
            .uri(format!("{}{}", self.base, events_path))
            .header("authorization", format!("Bearer {}", self.token))
            .header("accept", "text/event-stream")
            .body(Full::new(Bytes::new()))
            .map_err(|e| ClientError::Transport(e.to_string()))?;
        let resp = self
            .streams
            .request(req)
            .await
            .map_err(|e| ClientError::Transport(e.to_string()))?;
        if resp.status().as_u16() >= 400 {
            let status = resp.status().as_u16();
            let bytes = resp
                .into_body()
                .collect()
                .await
                .map_err(|e| ClientError::Transport(e.to_string()))?
                .to_bytes();
            let err: ApiError = serde_json::from_slice(&bytes)
                .map_err(|_| ClientError::Decode(format!("status {status}")))?;
            return Err(ClientError::Api(err));
        }
        let body = resp.into_body();
        Ok(futures::stream::unfold(
            (body, Vec::<u8>::new()),
            |(mut body, mut buf)| async move {
                loop {
                    if let Some(end) = buf.windows(2).position(|w| w == b"\n\n") {
                        let block: Vec<u8> = buf.drain(..end + 2).collect();
                        let text = String::from_utf8_lossy(&block);
                        let data: String = text
                            .lines()
                            .filter_map(|l| l.strip_prefix("data: "))
                            .collect::<Vec<_>>()
                            .join("\n");
                        if data.is_empty() {
                            continue; // a comment (keepalive)
                        }
                        let item = serde_json::from_str::<StreamMessage>(&data)
                            .map_err(|e| ClientError::Decode(e.to_string()));
                        return Some((item, (body, buf)));
                    }
                    match body.frame().await {
                        Some(Ok(frame)) => {
                            if let Some(d) = frame.data_ref() {
                                buf.extend_from_slice(d);
                            }
                        }
                        Some(Err(e)) => {
                            return Some((Err(ClientError::Transport(e.to_string())), (body, buf)))
                        }
                        None => return None,
                    }
                }
            },
        ))
    }
}
