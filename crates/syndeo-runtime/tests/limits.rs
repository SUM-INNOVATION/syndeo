//! The runtime's own limits, held under concurrency, against the runtime
//! binary as a separate process over TLS. The mock engine stands in for a
//! browser; nothing here is about the browser.

mod support;

use serde_json::{json, Value};
use support::*;
use syndeo_runtime_client::{Client, ClientError};
use syndeo_runtime_core::error::ErrorCode;
use syndeo_runtime_core::model::*;

fn create_body() -> Value {
    json!(CreateSession {
        profile: ProfileKind::Ephemeral,
        viewport: Viewport::default(),
        network: NetworkPolicy {
            allow_origins: vec!["https://forms.example".into()],
            deny_origins: vec![],
            downloads: false,
        },
        label: Some("limits".into()),
        locale: None,
        idle_timeout_s: None,
        open: false,
    })
}

async fn sessions(app: &Client) -> usize {
    app.call("list_sessions", &[], None, None)
        .await
        .unwrap()
        .body["sessions"]
        .as_array()
        .map(Vec::len)
        .unwrap()
}

fn code(e: &ClientError) -> ErrorCode {
    e.code().unwrap_or_else(|| panic!("not an API error: {e}"))
}

/// Creations that race each other never take the runtime past its session
/// limit: exactly the limit's worth succeed, whichever tenant asks, and the
/// rest are told the runtime is at its limit.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn racing_creations_never_pass_the_session_limit() {
    const LIMIT: usize = 2;
    for round in 0..5 {
        let server = Server::start_with(
            "mock",
            vec![],
            vec![],
            vec!["--max-sessions".into(), LIMIT.to_string()],
        );
        let attempts = (0..24).map(|i| {
            let app = if i % 2 == 0 {
                server.a.app.clone()
            } else {
                server.b.app.clone()
            };
            let key = format!("race-{round}-{i:04}");
            async move {
                app.call("create_session", &[], Some(create_body()), Some(&key))
                    .await
            }
        });
        let results = futures::future::join_all(attempts).await;
        let created = results.iter().filter(|r| r.is_ok()).count();
        for r in &results {
            if let Err(e) = r {
                assert_eq!(code(e), ErrorCode::ResourceExhausted, "round {round}: {e}");
            }
        }
        let listed = sessions(&server.a.app).await + sessions(&server.b.app).await;
        assert_eq!(created, LIMIT, "round {round}: {created} created");
        assert_eq!(listed, LIMIT, "round {round}: {listed} listed");
    }
}

/// A TLS connection to the runtime that trusts its test certificate.
async fn tls_to(
    server: &Server,
) -> std::io::Result<tokio_rustls::client::TlsStream<tokio::net::TcpStream>> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut roots = rustls::RootCertStore::empty();
    for cert in rustls_pemfile::certs(&mut &server.ca[..]) {
        roots.add(cert.unwrap()).unwrap();
    }
    let config = rustls::ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let addr = server.base.trim_start_matches("https://").to_owned();
    let tcp = tokio::net::TcpStream::connect(&addr).await?;
    let name = rustls::pki_types::ServerName::try_from("127.0.0.1").unwrap();
    tokio_rustls::TlsConnector::from(std::sync::Arc::new(config))
        .connect(name, tcp)
        .await
}

/// Read until the other side closes, or `limit` passes: how long that took,
/// and what was read. None if it was still open at the end.
async fn closed_within<S: tokio::io::AsyncRead + Unpin>(
    stream: &mut S,
    limit: std::time::Duration,
) -> Option<(std::time::Duration, Vec<u8>)> {
    use tokio::io::AsyncReadExt;
    let start = std::time::Instant::now();
    let mut seen = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let left = limit.checked_sub(start.elapsed())?;
        match tokio::time::timeout(left, stream.read(&mut buf)).await {
            Err(_) => return None,
            Ok(Ok(0)) | Ok(Err(_)) => return Some((start.elapsed(), seen)),
            Ok(Ok(n)) => seen.extend_from_slice(&buf[..n]),
        }
    }
}

/// A connection beyond the limit is closed as it arrives, before TLS, while
/// the ones within it are untouched; once one of those goes, its place is
/// taken by the next.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_connection_beyond_the_limit_is_closed_and_a_freed_place_is_reused() {
    let server = Server::start_with(
        "mock",
        vec![],
        vec![],
        vec!["--max-connections".into(), "2".into()],
    );
    let addr = server.base.trim_start_matches("https://").to_owned();
    // Two connections that say nothing: within the limit, and held open
    // until the TLS handshake's own 10-second limit.
    let first = tokio::net::TcpStream::connect(&addr).await.unwrap();
    let mut second = tokio::net::TcpStream::connect(&addr).await.unwrap();
    let mut third = tokio::net::TcpStream::connect(&addr).await.unwrap();
    let wait = std::time::Duration::from_secs(5);
    let (took, said) = closed_within(&mut third, wait)
        .await
        .expect("the third connection was left open");
    assert!(said.is_empty(), "nothing is said to it: {said:?}");
    assert!(
        took < std::time::Duration::from_secs(2),
        "closed after {took:?}"
    );
    assert!(
        closed_within(&mut second, std::time::Duration::from_millis(500))
            .await
            .is_none(),
        "the second connection, within the limit, was closed"
    );
    // A whole request cannot get in while both places are held.
    assert!(
        tls_to(&server).await.is_err(),
        "a TLS connection got in at the limit"
    );

    drop(first);
    let start = std::time::Instant::now();
    loop {
        if let Ok(mut tls) = tls_to(&server).await {
            use tokio::io::AsyncWriteExt;
            tls.write_all(
                b"GET /v1/health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
            )
            .await
            .unwrap();
            let (_, said) = closed_within(&mut tls, wait).await.expect("no answer");
            let said = String::from_utf8_lossy(&said);
            assert!(said.starts_with("HTTP/1.1 200"), "{said}");
            break;
        }
        assert!(start.elapsed() < wait, "the freed place was not reused");
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
}

/// A connection that starts a request and never finishes its head is
/// closed once the header timeout passes; a whole request is answered.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_request_head_left_unfinished_is_closed_at_the_header_timeout() {
    use tokio::io::AsyncWriteExt;
    let server = Server::start_with(
        "mock",
        vec![],
        vec![],
        vec!["--header-timeout-s".into(), "0.5".into()],
    );
    let mut whole = tls_to(&server).await.unwrap();
    whole
        .write_all(b"GET /v1/health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let (_, said) = closed_within(&mut whole, std::time::Duration::from_secs(5))
        .await
        .expect("no answer to a whole request");
    assert!(String::from_utf8_lossy(&said).starts_with("HTTP/1.1 200"));

    let mut partial = tls_to(&server).await.unwrap();
    partial
        .write_all(b"GET /v1/health HTTP/1.1\r\nHost: 127.0.0.1\r\n")
        .await
        .unwrap();
    let (took, said) = closed_within(&mut partial, std::time::Duration::from_secs(10))
        .await
        .expect("a connection with an unfinished request head was left open");
    assert!(
        took >= std::time::Duration::from_millis(400),
        "closed after {took:?}, before the timeout"
    );
    let said = String::from_utf8_lossy(&said);
    assert!(
        said.is_empty() || said.starts_with("HTTP/1.1 408"),
        "answered: {said}"
    );
}
