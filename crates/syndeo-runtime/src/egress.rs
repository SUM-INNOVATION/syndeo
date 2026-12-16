//! The session's egress proxy: the only way its browser reaches the network.
//!
//! Every connection the browser makes arrives here, as `CONNECT host:port`
//! for TLS and WebSockets or as an absolute-form request for plain HTTP. The
//! proxy decides against the session's policy, resolves the name itself,
//! refuses if any candidate address is outside what is allowed, and connects
//! to the address it checked — so a name cannot be made to resolve to a
//! private address between the check and the connection.
//!
//! It never terminates TLS: the browser verifies certificates end to end, as
//! it would without a proxy.
//!
//! The policy is the session's, not the controller's: it holds the same while
//! an agent drives, while a person drives, and across every transfer.

use bytes::Bytes;
use http::{Method, Request, Response, StatusCode};
use http_body_util::{combinators::BoxBody, BodyExt, Empty, Full};
use hyper::body::Incoming;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use std::collections::VecDeque;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};

use crate::netns::SessionNet;

/// An origin pattern: `https://example.com`, `https://*.example.com`,
/// `http://127.0.0.1:8080`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginPattern {
    pub scheme: String,
    /// Lowercase; a leading `*.` matches any subdomain (not the bare domain).
    pub host: String,
    pub port: u16,
}

impl OriginPattern {
    pub fn parse(text: &str) -> Result<Self, String> {
        let (scheme, rest) = text
            .split_once("://")
            .ok_or_else(|| format!("{text}: not an origin"))?;
        let scheme = scheme.to_ascii_lowercase();
        let default_port = match scheme.as_str() {
            "https" => 443,
            "http" => 80,
            _ => return Err(format!("{text}: only http and https origins")),
        };
        let rest = rest.strip_suffix('/').unwrap_or(rest);
        if rest.contains('/') || rest.contains('?') || rest.contains('#') || rest.contains('@') {
            return Err(format!("{text}: an origin has no path, query or user"));
        }
        let (host, port) = match rest.rsplit_once(':') {
            Some((h, p)) if !h.ends_with(']') || rest.starts_with('[') => match p.parse::<u16>() {
                Ok(p) => (h, p),
                Err(_) => (rest, default_port),
            },
            _ => (rest, default_port),
        };
        let host = host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .to_ascii_lowercase();
        let bare = host.strip_prefix("*.").unwrap_or(&host);
        if bare.is_empty() || bare.contains('*') {
            return Err(format!("{text}: a wildcard may only be a leading *."));
        }
        Ok(OriginPattern { scheme, host, port })
    }

    pub fn matches(&self, scheme: &str, host: &str, port: u16) -> bool {
        if self.scheme != scheme || self.port != port {
            return false;
        }
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        match self.host.strip_prefix("*.") {
            Some(domain) => host.len() > domain.len() + 1 && host.ends_with(&format!(".{domain}")),
            None => self.host == host,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct EgressPolicy {
    /// Empty: any public destination on ports 80 and 443.
    pub allow: Vec<OriginPattern>,
    pub deny: Vec<OriginPattern>,
    /// Non-public addresses the operator allowed for this deployment (test
    /// fixtures, an internal service). Exact address and port.
    pub private_exceptions: Vec<SocketAddr>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Refusal {
    pub scheme: String,
    pub host: String,
    pub port: u16,
    pub reason: &'static str,
}

impl EgressPolicy {
    /// The name-level decision, before resolution.
    pub fn check_name(&self, scheme: &str, host: &str, port: u16) -> Result<(), &'static str> {
        if self.deny.iter().any(|p| p.matches(scheme, host, port)) {
            return Err("denied by the session's policy");
        }
        if self.allow.is_empty() {
            if port != 80 && port != 443 {
                return Err("only ports 80 and 443 without an explicit allowance");
            }
            return Ok(());
        }
        if self.allow.iter().any(|p| p.matches(scheme, host, port)) {
            Ok(())
        } else {
            Err("not in the session's allowed origins")
        }
    }

    /// The address-level decision, after resolution.
    pub fn check_address(&self, addr: SocketAddr) -> Result<(), &'static str> {
        if syndeo_reach::is_public(addr.ip()) || self.private_exceptions.contains(&addr) {
            Ok(())
        } else {
            Err("resolves to a non-public address")
        }
    }

    /// Whether a navigation target may be loaded at all: checked by the
    /// server before it asks the browser, so a refusal is reported clearly.
    pub fn check_url(&self, url: &url::Url) -> Result<(), &'static str> {
        let scheme = url.scheme();
        if scheme != "http" && scheme != "https" {
            return Err("only http and https addresses");
        }
        let host = url.host_str().ok_or("no host")?;
        let host = host.trim_start_matches('[').trim_end_matches(']');
        let port = url.port_or_known_default().ok_or("no port")?;
        self.check_name(scheme, host, port)?;
        if let Ok(ip) = host.parse::<IpAddr>() {
            self.check_address(SocketAddr::new(ip, port))?;
        }
        Ok(())
    }
}

/// A running proxy for one session.
pub struct Egress {
    pub addr: SocketAddr,
    /// The session's network namespace, if the proxy listens inside one.
    pub network: Option<Arc<SessionNet>>,
    refusals: Arc<Mutex<VecDeque<Refusal>>>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Egress {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Egress {
    /// The most recent refusals, newest last.
    pub fn refusals(&self) -> Vec<Refusal> {
        self.refusals.lock().unwrap().iter().cloned().collect()
    }

    /// Start the proxy. It holds at most `max_connections` of the browser's
    /// connections at once; one more is closed as it arrives and recorded
    /// as a refusal. Each connection holds at most one connection to the
    /// network at a time, so this bounds those too.
    pub async fn start(policy: EgressPolicy, max_connections: usize) -> std::io::Result<Egress> {
        let listener = std::net::TcpListener::bind((IpAddr::from([127, 0, 0, 1]), 0))?;
        Self::serve(listener, policy, max_connections, None)
    }

    /// Serve on `listener`. Inside a session's network namespace, `network`
    /// is that namespace, kept for as long as the proxy is.
    pub fn serve(
        listener: std::net::TcpListener,
        policy: EgressPolicy,
        max_connections: usize,
        network: Option<Arc<SessionNet>>,
    ) -> std::io::Result<Egress> {
        listener.set_nonblocking(true)?;
        let listener = TcpListener::from_std(listener)?;
        let addr = listener.local_addr()?;
        let refusals = Arc::new(Mutex::new(VecDeque::new()));
        let state = Arc::new(State {
            policy,
            refusals: refusals.clone(),
        });
        let open = Arc::new(tokio::sync::Semaphore::new(max_connections));
        let task = tokio::spawn(async move {
            loop {
                let Ok((stream, peer)) = listener.accept().await else {
                    continue;
                };
                if !peer.ip().is_loopback() {
                    continue;
                }
                let Ok(permit) = open.clone().try_acquire_owned() else {
                    drop(stream);
                    state.record("", "", 0, "the session's connection limit");
                    continue;
                };
                let state = state.clone();
                tokio::spawn(async move {
                    let _permit = permit;
                    let service = service_fn(move |req| handle(state.clone(), req));
                    let _ = hyper::server::conn::http1::Builder::new()
                        .preserve_header_case(true)
                        .title_case_headers(true)
                        .serve_connection(TokioIo::new(stream), service)
                        .with_upgrades()
                        .await;
                });
            }
        });
        Ok(Egress {
            addr,
            network,
            refusals,
            task,
        })
    }
}

struct State {
    policy: EgressPolicy,
    refusals: Arc<Mutex<VecDeque<Refusal>>>,
}

impl State {
    fn refuse(&self, scheme: &str, host: &str, port: u16, reason: &'static str) -> Response<Body> {
        self.record(scheme, host, port, reason);
        status(StatusCode::FORBIDDEN, reason)
    }

    fn record(&self, scheme: &str, host: &str, port: u16, reason: &'static str) {
        tracing::info!(target: "egress", scheme, host, port, reason, "refused");
        let mut r = self.refusals.lock().unwrap();
        if r.len() >= 100 {
            r.pop_front();
        }
        r.push_back(Refusal {
            scheme: scheme.to_owned(),
            host: host.to_owned(),
            port,
            reason,
        });
    }

    /// Resolve and pick an address every check passes for. All candidates
    /// must be acceptable: one private answer among public ones is treated as
    /// an attempt to reach the private one.
    async fn resolve(&self, host: &str, port: u16) -> Result<SocketAddr, &'static str> {
        let candidates: Vec<SocketAddr> = match host.parse::<IpAddr>() {
            Ok(ip) => vec![SocketAddr::new(ip, port)],
            Err(_) => tokio::time::timeout(
                Duration::from_secs(10),
                tokio::net::lookup_host((host, port)),
            )
            .await
            .map_err(|_| "name resolution timed out")?
            .map_err(|_| "name did not resolve")?
            .collect(),
        };
        if candidates.is_empty() {
            return Err("name did not resolve");
        }
        for c in &candidates {
            self.policy.check_address(*c)?;
        }
        Ok(candidates[0])
    }
}

type Body = BoxBody<Bytes, hyper::Error>;

/// Returned for a refused plain-HTTP request: the connection is dropped, so
/// the browser shows a network error. Answering with a page instead would put
/// runtime-written content under the refused origin.
#[derive(Debug)]
struct Refused;

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("refused by the session's network policy")
    }
}

impl std::error::Error for Refused {}

type Answer = Result<Response<Body>, Box<dyn std::error::Error + Send + Sync>>;

fn status(code: StatusCode, text: &'static str) -> Response<Body> {
    let mut r = Response::new(
        Full::new(Bytes::from_static(text.as_bytes()))
            .map_err(|n| match n {})
            .boxed(),
    );
    *r.status_mut() = code;
    r
}

fn split_authority(authority: &str, default_port: u16) -> Option<(String, u16)> {
    let uri: http::uri::Authority = authority.parse().ok()?;
    let host = uri
        .host()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_owned();
    Some((host, uri.port_u16().unwrap_or(default_port)))
}

const HOP_BY_HOP: &[&str] = &[
    "connection",
    "proxy-connection",
    "keep-alive",
    "proxy-authorization",
    "proxy-authenticate",
    "te",
    "trailer",
    "upgrade",
];

async fn handle(state: Arc<State>, req: Request<Incoming>) -> Answer {
    if req.method() == Method::CONNECT {
        let Some((host, port)) = req
            .uri()
            .authority()
            .and_then(|a| split_authority(a.as_str(), 443))
        else {
            return Ok(status(StatusCode::BAD_REQUEST, "bad CONNECT target"));
        };
        // A tunnel carries TLS or a WebSocket; it is judged as https.
        if let Err(reason) = state.policy.check_name("https", &host, port) {
            return Ok(state.refuse("https", &host, port, reason));
        }
        let addr = match state.resolve(&host, port).await {
            Ok(a) => a,
            Err(reason) => return Ok(state.refuse("https", &host, port, reason)),
        };
        let upstream =
            match tokio::time::timeout(Duration::from_secs(10), TcpStream::connect(addr)).await {
                Ok(Ok(s)) => s,
                _ => return Ok(status(StatusCode::BAD_GATEWAY, "could not connect")),
            };
        tokio::spawn(async move {
            if let Ok(upgraded) = hyper::upgrade::on(req).await {
                let mut client = TokioIo::new(upgraded);
                let mut upstream = upstream;
                let _ = tokio::io::copy_bidirectional(&mut client, &mut upstream).await;
            }
        });
        return Ok(Response::new(Empty::new().map_err(|n| match n {}).boxed()));
    }

    // Plain HTTP in absolute form.
    let uri = req.uri().clone();
    if uri.scheme_str() != Some("http") {
        return Ok(status(
            StatusCode::BAD_REQUEST,
            "only absolute http:// requests or CONNECT",
        ));
    }
    let Some((host, port)) = uri
        .authority()
        .and_then(|a| split_authority(a.as_str(), 80))
    else {
        return Ok(status(StatusCode::BAD_REQUEST, "no host"));
    };
    if let Err(reason) = state.policy.check_name("http", &host, port) {
        state.refuse("http", &host, port, reason);
        return Err(Box::new(Refused));
    }
    let addr = match state.resolve(&host, port).await {
        Ok(a) => a,
        Err(reason) => {
            state.refuse("http", &host, port, reason);
            return Err(Box::new(Refused));
        }
    };
    let upstream =
        match tokio::time::timeout(Duration::from_secs(10), TcpStream::connect(addr)).await {
            Ok(Ok(s)) => s,
            _ => return Ok(status(StatusCode::BAD_GATEWAY, "could not connect")),
        };
    let (mut sender, conn) =
        match hyper::client::conn::http1::handshake(TokioIo::new(upstream)).await {
            Ok(x) => x,
            Err(_) => return Ok(status(StatusCode::BAD_GATEWAY, "upstream handshake failed")),
        };
    tokio::spawn(conn);

    let (mut parts, body) = req.into_parts();
    let path = uri.path_and_query().map(|p| p.as_str()).unwrap_or("/");
    parts.uri = path.parse().unwrap_or_else(|_| http::Uri::from_static("/"));
    for h in HOP_BY_HOP {
        parts.headers.remove(*h);
    }
    if !parts.headers.contains_key(http::header::HOST) {
        if let Some(a) = uri.authority() {
            if let Ok(v) = a.as_str().parse() {
                parts.headers.insert(http::header::HOST, v);
            }
        }
    }
    let upstream_req = Request::from_parts(parts, body);
    match sender.send_request(upstream_req).await {
        Ok(resp) => {
            let (mut parts, body) = resp.into_parts();
            for h in HOP_BY_HOP {
                parts.headers.remove(*h);
            }
            Ok(Response::from_parts(parts, body.boxed()))
        }
        Err(_) => Ok(status(StatusCode::BAD_GATEWAY, "upstream failed")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[test]
    fn origin_patterns_parse_and_match_exactly() {
        let p = OriginPattern::parse("https://Example.com").unwrap();
        assert!(p.matches("https", "example.com", 443));
        assert!(p.matches("https", "EXAMPLE.com.", 443));
        assert!(!p.matches("http", "example.com", 443));
        assert!(!p.matches("https", "example.com", 8443));
        assert!(!p.matches("https", "evil-example.com", 443));
        assert!(!p.matches("https", "example.com.evil.net", 443));
        let w = OriginPattern::parse("https://*.example.com").unwrap();
        assert!(w.matches("https", "a.example.com", 443));
        assert!(w.matches("https", "a.b.example.com", 443));
        assert!(!w.matches("https", "example.com", 443));
        assert!(!w.matches("https", "aexample.com", 443));
        let l = OriginPattern::parse("http://127.0.0.1:8080").unwrap();
        assert!(l.matches("http", "127.0.0.1", 8080));
        let v6 = OriginPattern::parse("http://[::1]:8080").unwrap();
        assert!(v6.matches("http", "::1", 8080));
        for bad in [
            "example.com",
            "ftp://x",
            "https://a.com/path",
            "https://u@a.com",
            "https://a.*.com",
            "https://*",
        ] {
            assert!(OriginPattern::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn deny_wins_and_private_addresses_need_an_operator_exception() {
        let policy = EgressPolicy {
            allow: vec![OriginPattern::parse("https://*.example.com").unwrap()],
            deny: vec![OriginPattern::parse("https://admin.example.com").unwrap()],
            private_exceptions: vec!["127.0.0.1:8080".parse().unwrap()],
        };
        assert!(policy.check_name("https", "www.example.com", 443).is_ok());
        assert!(policy
            .check_name("https", "admin.example.com", 443)
            .is_err());
        assert!(policy.check_name("https", "other.net", 443).is_err());
        assert!(policy
            .check_address("93.184.215.14:443".parse().unwrap())
            .is_ok());
        assert!(policy
            .check_address("10.0.0.1:443".parse().unwrap())
            .is_err());
        assert!(policy
            .check_address("169.254.169.254:80".parse().unwrap())
            .is_err());
        assert!(policy
            .check_address("127.0.0.1:8080".parse().unwrap())
            .is_ok());
        assert!(policy
            .check_address("127.0.0.1:8081".parse().unwrap())
            .is_err());
        let open = EgressPolicy::default();
        assert!(open.check_name("https", "anything.net", 443).is_ok());
        assert!(open.check_name("https", "anything.net", 22).is_err());
        for bad in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "chrome://settings",
            "data:text/html,x",
        ] {
            assert!(
                open.check_url(&url::Url::parse(bad).unwrap()).is_err(),
                "{bad}"
            );
        }
    }

    async fn origin_server() -> SocketAddr {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let (mut s, _) = l.accept().await.unwrap();
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let _ = s.read(&mut buf).await;
                    let _ = s
                        .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\nConnection: close\r\n\r\norigin")
                        .await;
                });
            }
        });
        addr
    }

    async fn through(proxy: SocketAddr, request: String) -> String {
        let mut s = TcpStream::connect(proxy).await.unwrap();
        s.write_all(request.as_bytes()).await.unwrap();
        let mut out = Vec::new();
        let _ = tokio::time::timeout(Duration::from_secs(5), s.read_to_end(&mut out)).await;
        String::from_utf8_lossy(&out).into_owned()
    }

    #[tokio::test]
    async fn the_proxy_forwards_what_is_allowed_and_refuses_the_rest() {
        let origin = origin_server().await;
        let allowed = format!("http://{origin}");
        let egress = Egress::start(
            EgressPolicy {
                allow: vec![OriginPattern::parse(&allowed).unwrap()],
                deny: vec![],
                private_exceptions: vec![origin],
            },
            64,
        )
        .await
        .unwrap();

        let ok = through(
            egress.addr,
            format!(
                "GET http://{origin}/x HTTP/1.1\r\nHost: {origin}\r\nConnection: close\r\n\r\n"
            ),
        )
        .await;
        assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
        assert!(ok.ends_with("origin"));

        // Same address, other port: not allowed by name, refused.
        let other = format!("127.0.0.1:{}", origin.port() + 1);
        let refused = through(
            egress.addr,
            format!("GET http://{other}/ HTTP/1.1\r\nHost: {other}\r\nConnection: close\r\n\r\n"),
        )
        .await;
        assert!(
            refused.is_empty(),
            "no content is served for a refused origin: {refused}"
        );

        // A tunnel to the allowed origin's address is judged as https and refused.
        let tunnel = through(
            egress.addr,
            format!("CONNECT {origin} HTTP/1.1\r\nHost: {origin}\r\n\r\n"),
        )
        .await;
        assert!(tunnel.starts_with("HTTP/1.1 403"), "{tunnel}");
        assert_eq!(egress.refusals().len(), 2);
    }

    #[tokio::test]
    async fn a_public_name_that_resolves_privately_is_refused() {
        // `localhost` is allowed by name here; it resolves to loopback, which
        // the operator did not allow: the address check refuses it.
        let egress = Egress::start(
            EgressPolicy {
                allow: vec![OriginPattern::parse("https://localhost").unwrap()],
                ..Default::default()
            },
            64,
        )
        .await
        .unwrap();
        let r = through(
            egress.addr,
            "CONNECT localhost:443 HTTP/1.1\r\nHost: localhost:443\r\n\r\n".into(),
        )
        .await;
        assert!(r.starts_with("HTTP/1.1 403"), "{r}");
        assert_eq!(
            egress.refusals()[0].reason,
            "resolves to a non-public address"
        );
    }

    #[tokio::test]
    async fn a_tunnel_to_an_allowed_destination_carries_bytes_both_ways() {
        // An echo server stands in for a TLS origin; the operator allows its
        // loopback address so the test needs no network.
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let echo = l.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let mut buf = [0u8; 5];
            s.read_exact(&mut buf).await.unwrap();
            s.write_all(&buf).await.unwrap();
        });
        let egress = Egress::start(
            EgressPolicy {
                allow: vec![
                    OriginPattern::parse(&format!("https://127.0.0.1:{}", echo.port())).unwrap(),
                ],
                deny: vec![],
                private_exceptions: vec![echo],
            },
            64,
        )
        .await
        .unwrap();
        let mut s = TcpStream::connect(egress.addr).await.unwrap();
        s.write_all(format!("CONNECT {echo} HTTP/1.1\r\nHost: {echo}\r\n\r\n").as_bytes())
            .await
            .unwrap();
        let mut head = [0u8; 19];
        s.read_exact(&mut head).await.unwrap();
        assert_eq!(&head[..12], b"HTTP/1.1 200");
        // Skip the rest of the response head.
        let mut rest = Vec::new();
        while !rest.ends_with(b"\r\n\r\n") && !(head.ends_with(b"\r\n\r\n") && rest.is_empty()) {
            let mut b = [0u8; 1];
            s.read_exact(&mut b).await.unwrap();
            rest.push(b[0]);
            if [&head[..], &rest[..]].concat().ends_with(b"\r\n\r\n") {
                break;
            }
        }
        s.write_all(b"hello").await.unwrap();
        let mut back = [0u8; 5];
        s.read_exact(&mut back).await.unwrap();
        assert_eq!(&back, b"hello");
    }

    /// The proxy holds at most its limit of the browser's connections: one
    /// more is closed as it arrives and recorded as a refusal, and a place
    /// given back is taken by the next.
    #[tokio::test]
    async fn the_proxy_holds_no_more_connections_than_its_limit() {
        let egress = Egress::start(EgressPolicy::default(), 2).await.unwrap();
        let first = TcpStream::connect(egress.addr).await.unwrap();
        let _second = TcpStream::connect(egress.addr).await.unwrap();
        let mut third = TcpStream::connect(egress.addr).await.unwrap();
        let mut out = Vec::new();
        let closed = tokio::time::timeout(Duration::from_secs(5), third.read_to_end(&mut out))
            .await
            .expect("the connection beyond the limit was left open");
        assert!(closed.is_ok() || out.is_empty(), "{closed:?}");
        assert!(out.is_empty(), "it was answered: {out:?}");
        assert!(
            egress
                .refusals()
                .iter()
                .any(|r| r.reason == "the session's connection limit"),
            "{:?}",
            egress.refusals()
        );

        drop(first);
        let start = std::time::Instant::now();
        loop {
            // A served connection is answered: a private destination is
            // refused with 403 by the policy, not by the limit.
            let said = through(
                egress.addr,
                "CONNECT 10.0.0.1:443 HTTP/1.1\r\nHost: 10.0.0.1:443\r\n\r\n".into(),
            )
            .await;
            if said.starts_with("HTTP/1.1 403") {
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "the freed place was not reused: {said:?}"
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}
