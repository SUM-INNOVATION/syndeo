//! The HTTP interface: routing from the operation table, bearer
//! authentication, JSON bodies, server-sent events for streams, TLS.

use crate::runtime::Runtime;
use crate::throttle::{CredentialLimits, Gate, Refusal};
use bytes::{Bytes, BytesMut};
use http::{HeaderValue, Method, Request, Response, StatusCode};
use http_body_util::{combinators::BoxBody, BodyExt, Full, StreamBody};
use hyper::body::{Frame, Incoming};
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use serde_json::{json, Value};
use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use syndeo_runtime_core::error::{ApiError, ErrorCode};
use syndeo_runtime_core::{ops, API_VERSION};
use tokio::net::TcpListener;

type Body = BoxBody<Bytes, Infallible>;

const MAX_BODY: usize = 16 * 1024 * 1024;

/// How many connections may be open at once, how long one has to send a
/// request, and what one credential may ask of the server.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Connections beyond this are closed as they arrive, before TLS.
    pub max_connections: usize,
    /// A connection that has not sent a whole request head in this time,
    /// including one idle between requests, is closed.
    pub header_timeout: Duration,
    /// A request body must start arriving within this time, and earns one
    /// second more for every `body_min_rate` bytes that arrive.
    pub body_timeout: Duration,
    /// Bytes a second below which a body runs out of time.
    pub body_min_rate: u64,
    /// What each credential may have in flight, and how fast it may ask.
    pub credential: CredentialLimits,
}

impl Limits {
    /// The defaults, derived rather than chosen:
    /// - connections: half the process's open-file limit, so connections
    ///   alone cannot take the descriptors that state files, the audit log,
    ///   egress proxies and engines need. Not yet measured under load.
    /// - header timeout: hyper's own default, 30 seconds, which applies only
    ///   when a timer is set, and none was before.
    /// - body: Apache httpd's mod_reqtimeout default, `body=20,MinRate=500`:
    ///   20 seconds, and a second more for every 500 bytes received. The
    ///   body is read only after the credential is authenticated, so only a
    ///   credential holder can send one slowly, and it counts against that
    ///   credential's requests in flight while it does.
    /// - per credential: provisional, not measured. No engine runs, so no
    ///   agent's real request pattern exists to size them from. Requests in
    ///   flight default to twice the session limit (set by the caller, who
    ///   knows it); the rate to 50 a second with bursts of 100, far above
    ///   what one agent driving a browser is expected to need and well
    ///   below what one credential could otherwise ask.
    pub fn derived() -> Limits {
        let files = crate::util::open_file_limit();
        Limits {
            max_connections: (files / 2).max(1),
            header_timeout: Duration::from_secs(30),
            body_timeout: Duration::from_secs(20),
            body_min_rate: 500,
            credential: CredentialLimits {
                in_flight: 32,
                rate: 50.0,
                burst: 100.0,
            },
        }
    }
}

/// Why a body could not be read.
enum BodyError {
    TooLarge,
    TimedOut,
    Unreadable,
}

/// Read a whole body of at most `max` bytes. It must start within `initial`
/// and keeps earning a second for every `min_rate` bytes that arrive, as
/// mod_reqtimeout's `body=` does.
async fn read_body<B>(
    mut body: B,
    max: usize,
    initial: Duration,
    min_rate: u64,
) -> Result<Bytes, BodyError>
where
    B: hyper::body::Body<Data = Bytes> + Unpin,
{
    let start = tokio::time::Instant::now();
    let mut deadline = start + initial;
    let mut buf = BytesMut::new();
    loop {
        let frame = match tokio::time::timeout_at(deadline, body.frame()).await {
            Err(_) => return Err(BodyError::TimedOut),
            Ok(None) => return Ok(buf.freeze()),
            Ok(Some(Err(_))) => return Err(BodyError::Unreadable),
            Ok(Some(Ok(f))) => f,
        };
        if let Ok(data) = frame.into_data() {
            if buf.len() + data.len() > max {
                return Err(BodyError::TooLarge);
            }
            buf.extend_from_slice(&data);
            deadline = start
                + initial
                + Duration::from_secs_f64(buf.len() as f64 / min_rate.max(1) as f64);
        }
    }
}

fn refused(r: Refusal) -> Response<Body> {
    let (e, wait) = match r {
        Refusal::InFlight { max } => (
            ApiError::new(
                ErrorCode::RateLimited,
                "this credential has as many requests in flight as it may",
            )
            .with_detail(json!({ "limit": "requests_in_flight", "max": max })),
            Duration::from_secs(1),
        ),
        Refusal::Rate { retry_after } => (
            ApiError::new(
                ErrorCode::RateLimited,
                "this credential is sending requests faster than it may",
            )
            .with_detail(json!({
                "limit": "request_rate",
                "retry_after_ms": retry_after.as_millis().max(1),
            })),
            retry_after,
        ),
    };
    let mut r = error_response(&e);
    // RFC 9110 section 10.2.3: whole seconds, rounded up.
    let seconds = wait.as_secs() + u64::from(wait.subsec_nanos() > 0);
    r.headers_mut()
        .insert(http::header::RETRY_AFTER, HeaderValue::from(seconds.max(1)));
    r
}

fn json_response(status: u16, body: &Value, epoch: Option<u64>) -> Response<Body> {
    let mut r = Response::new(Full::new(Bytes::from(serde_json::to_vec(body).unwrap())).boxed());
    *r.status_mut() = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let h = r.headers_mut();
    h.insert(
        http::header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    h.insert(
        http::header::CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
    );
    h.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        "syndeo-api-version",
        HeaderValue::from_str(&API_VERSION.to_string()).unwrap(),
    );
    if let Some(e) = epoch {
        h.insert("syndeo-control-epoch", HeaderValue::from(e));
    }
    r
}

fn error_response(e: &ApiError) -> Response<Body> {
    let mut r = json_response(
        e.code.http_status(),
        &serde_json::to_value(e).unwrap(),
        None,
    );
    if e.code == ErrorCode::Unauthenticated {
        r.headers_mut().insert(
            http::header::WWW_AUTHENTICATE,
            HeaderValue::from_static("Bearer"),
        );
    }
    r
}

async fn handle(
    rt: Arc<Runtime>,
    gate: Arc<Gate>,
    limits: Limits,
    req: Request<Incoming>,
) -> Result<Response<Body>, Infallible> {
    let method = req.method().clone();
    let path = req.uri().path().to_owned();
    if method == Method::GET && path == "/v1/health" {
        return Ok(json_response(
            200,
            &json!({"live": true, "ready": true}),
            None,
        ));
    }
    let Some((spec, ids)) = ops::route(method.as_str(), &path) else {
        let e = ApiError::new(ErrorCode::NotFound, "no such operation in this API version")
            .with_detail(json!({ "supported_versions": [API_VERSION.to_string()] }));
        return Ok(error_response(&e));
    };
    let header = |name: &str| {
        req.headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
    };
    let principal = match rt.auth.authenticate(header("authorization").as_deref()) {
        Ok(p) => p,
        Err(e) => return Ok(error_response(&e)),
    };
    // Counted from here, through the body's arrival, to the response. An
    // event stream spends a token but is not held: it is meant to stay open.
    let streaming = spec.name == "stream_events";
    let _ticket = match gate.admit(&principal.credential, Instant::now(), !streaming) {
        Ok(t) => t,
        Err(r) => return Ok(refused(r)),
    };

    if streaming {
        if !principal.has_scope(spec.scope) {
            return Ok(error_response(&ApiError::new(
                ErrorCode::Forbidden,
                "the credential lacks the media:view scope",
            )));
        }
        let session = ids
            .iter()
            .find(|(n, _)| *n == "session")
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        let stream = ids
            .iter()
            .find(|(n, _)| *n == "stream")
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        return Ok(match rt.stream_events(&principal, &session, &stream) {
            Ok(rx) => {
                let body = futures::stream::unfold(rx, |mut rx| async move {
                    rx.recv()
                        .await
                        .map(|b| (Ok::<_, Infallible>(Frame::data(b)), rx))
                });
                let mut r = Response::new(BodyExt::boxed(StreamBody::new(body)));
                let h = r.headers_mut();
                h.insert(
                    http::header::CONTENT_TYPE,
                    HeaderValue::from_static("text/event-stream"),
                );
                h.insert(
                    http::header::CACHE_CONTROL,
                    HeaderValue::from_static("no-store"),
                );
                r
            }
            Err(e) => error_response(&e),
        });
    }

    let key = header("idempotency-key");
    let timeout = header("syndeo-timeout-ms")
        .and_then(|t| t.parse::<u64>().ok())
        .map(Duration::from_millis);
    let bytes = match read_body(
        req.into_body(),
        MAX_BODY,
        limits.body_timeout,
        limits.body_min_rate,
    )
    .await
    {
        Ok(b) => b,
        Err(BodyError::TimedOut) => {
            let mut r = error_response(&ApiError::new(
                ErrorCode::RequestTimeout,
                "the request body did not arrive in time; nothing was executed",
            ));
            // The rest of the body may still be on its way: this connection
            // cannot carry another request.
            r.headers_mut()
                .insert(http::header::CONNECTION, HeaderValue::from_static("close"));
            return Ok(r);
        }
        Err(BodyError::TooLarge | BodyError::Unreadable) => {
            return Ok(error_response(&ApiError::new(
                ErrorCode::InvalidRequest,
                "the request body is too large or unreadable",
            )));
        }
    };
    let body: Value = if bytes.is_empty() {
        Value::Null
    } else {
        match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(_) => {
                return Ok(error_response(&ApiError::new(
                    ErrorCode::InvalidRequest,
                    "the body is not JSON",
                )))
            }
        }
    };
    Ok(
        match rt
            .execute(&principal, spec, &ids, body, key.as_deref(), timeout)
            .await
        {
            Ok(o) => json_response(o.status, &o.body, o.epoch.map(|e| e.0)),
            Err(e) => error_response(&e),
        },
    )
}

pub fn load_tls(cert: &Path, key: &Path) -> anyhow::Result<tokio_rustls::TlsAcceptor> {
    let certs = rustls_pemfile::certs(&mut std::io::BufReader::new(std::fs::File::open(cert)?))
        .collect::<Result<Vec<_>, _>>()?;
    let key = rustls_pemfile::private_key(&mut std::io::BufReader::new(std::fs::File::open(key)?))?
        .ok_or_else(|| anyhow::anyhow!("no private key in {}", key.display()))?;
    let mut config = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_no_client_auth()
    .with_single_cert(certs, key)?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(tokio_rustls::TlsAcceptor::from(Arc::new(config)))
}

/// Serve until `shutdown` resolves.
pub async fn serve(
    rt: Arc<Runtime>,
    listener: TcpListener,
    tls: Option<tokio_rustls::TlsAcceptor>,
    limits: Limits,
    shutdown: impl std::future::Future<Output = ()>,
) {
    tokio::pin!(shutdown);
    let open = Arc::new(tokio::sync::Semaphore::new(limits.max_connections));
    let gate = Gate::new(limits.credential);
    loop {
        let accepted = tokio::select! {
            r = listener.accept() => r,
            _ = &mut shutdown => return,
        };
        let (stream, peer): (tokio::net::TcpStream, SocketAddr) = match accepted {
            Ok(x) => x,
            Err(e) => {
                // Out of descriptors, most likely. Retrying at once would spin;
                // a second's pause is what axum 0.8's server and hyper 0.14's listener take.
                tracing::warn!(error = %e, "accepting a connection failed");
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_secs(1)) => continue,
                    _ = &mut shutdown => return,
                }
            }
        };
        let Ok(permit) = open.clone().try_acquire_owned() else {
            tracing::debug!(%peer, limit = limits.max_connections, "connection refused: at the connection limit");
            drop(stream);
            continue;
        };
        let rt = rt.clone();
        let tls = tls.clone();
        let gate = gate.clone();
        tokio::spawn(async move {
            let _permit = permit;
            let service = service_fn(move |req| handle(rt.clone(), gate.clone(), limits, req));
            let mut builder = hyper::server::conn::http1::Builder::new();
            builder
                .timer(TokioTimer::new())
                .header_read_timeout(limits.header_timeout);
            match tls {
                Some(acceptor) => {
                    match tokio::time::timeout(Duration::from_secs(10), acceptor.accept(stream))
                        .await
                    {
                        Ok(Ok(s)) => {
                            let _ = builder.serve_connection(TokioIo::new(s), service).await;
                        }
                        _ => tracing::debug!(%peer, "TLS handshake failed"),
                    }
                }
                None => {
                    let _ = builder
                        .serve_connection(TokioIo::new(stream), service)
                        .await;
                }
            }
        });
    }
}
