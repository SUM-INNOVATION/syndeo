//! The HTTP interface: routing from the operation table, bearer
//! authentication, JSON bodies, server-sent events for streams, TLS.

use crate::runtime::Runtime;
use bytes::Bytes;
use http::{HeaderValue, Method, Request, Response, StatusCode};
use http_body_util::{combinators::BoxBody, BodyExt, Full, Limited, StreamBody};
use hyper::body::{Frame, Incoming};
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use serde_json::{json, Value};
use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use syndeo_runtime_core::error::{ApiError, ErrorCode};
use syndeo_runtime_core::{ops, API_VERSION};
use tokio::net::TcpListener;

type Body = BoxBody<Bytes, Infallible>;

const MAX_BODY: usize = 16 * 1024 * 1024;

/// How many connections may be open at once, and how long one has to send
/// a request's headers.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Connections beyond this are closed as they arrive, before TLS.
    pub max_connections: usize,
    /// A connection that has not sent a whole request head in this time,
    /// including one idle between requests, is closed.
    pub header_timeout: Duration,
}

impl Limits {
    /// The defaults, derived rather than chosen:
    /// - connections: half the process's open-file limit, so connections
    ///   alone cannot take the descriptors that state files, the audit log,
    ///   egress proxies and engines need. Not yet measured under load.
    /// - header timeout: hyper's own default, 30 seconds, which applies only
    ///   when a timer is set, and none was before.
    pub fn derived() -> Limits {
        let mut limit = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: getrlimit writes only the struct it is given.
        let files = if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) } == 0 {
            usize::try_from(limit.rlim_cur).unwrap_or(usize::MAX)
        } else {
            256
        };
        Limits {
            max_connections: (files / 2).max(1),
            header_timeout: Duration::from_secs(30),
        }
    }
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

async fn handle(rt: Arc<Runtime>, req: Request<Incoming>) -> Result<Response<Body>, Infallible> {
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

    if spec.name == "stream_events" {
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
    let bytes = match Limited::new(req.into_body(), MAX_BODY).collect().await {
        Ok(b) => b.to_bytes(),
        Err(_) => {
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
        tokio::spawn(async move {
            let _permit = permit;
            let service = service_fn(move |req| handle(rt.clone(), req));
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
