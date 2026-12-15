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
        // Each tenant may take every place, and each credential may have all
        // its attempts in flight: what is raced here is the runtime's own
        // limit (tenant quotas and credential limits have tests of their own).
        let server = Server::start_with(
            "mock",
            vec![],
            vec![],
            vec![
                "--max-sessions".into(),
                LIMIT.to_string(),
                "--max-sessions-per-tenant".into(),
                LIMIT.to_string(),
                "--max-in-flight-per-credential".into(),
                "64".into(),
            ],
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

/// Creations racing within one tenant never take it past its quota, with
/// room to spare under the runtime's limit: exactly the quota succeed.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn racing_creations_never_pass_a_tenant_quota() {
    const QUOTA: usize = 2;
    for round in 0..5 {
        let server = Server::start_with(
            "mock",
            vec![],
            vec![],
            vec![
                "--max-sessions".into(),
                "16".into(),
                "--max-sessions-per-tenant".into(),
                QUOTA.to_string(),
                "--max-in-flight-per-credential".into(),
                "64".into(),
            ],
        );
        let attempts = (0..16).map(|i| {
            let app = server.a.app.clone();
            let key = format!("tenant-race-{round}-{i:04}");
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
        assert_eq!(created, QUOTA, "round {round}: {created} created");
        assert_eq!(sessions(&server.a.app).await, QUOTA, "round {round}");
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

/// What a raw request says back: its status line and body, once the
/// connection closes or `wait` passes.
async fn answer<S: tokio::io::AsyncRead + Unpin>(
    s: &mut S,
    wait: std::time::Duration,
) -> (std::time::Duration, String) {
    let (took, said) = closed_within(s, wait)
        .await
        .expect("the connection was neither answered and closed in time");
    (took, String::from_utf8_lossy(&said).into_owned())
}

fn post_head(token: &str, path: &str, length: usize, key: &str) -> String {
    format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {token}\r\n\
         Content-Type: application/json\r\nContent-Length: {length}\r\n\
         Idempotency-Key: {key}\r\nConnection: close\r\n\r\n"
    )
}

/// A body that does not arrive is cut off: the runtime answers 408
/// request_timeout, executes nothing, and closes the connection. A body that
/// keeps arriving above the minimum rate is read whole, however long it
/// takes beyond the initial time.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_body_that_stops_is_cut_off_and_one_that_keeps_coming_is_read() {
    use tokio::io::AsyncWriteExt;
    let server = Server::start_with(
        "mock",
        vec![],
        vec![],
        vec![
            "--body-timeout-s".into(),
            "0.5".into(),
            "--body-min-rate".into(),
            "1000".into(),
        ],
    );
    let token = server.tokens().0.to_owned();

    let mut stalled = tls_to(&server).await.unwrap();
    stalled
        .write_all(post_head(&token, "/v1/sessions", 2000, "stalled-1").as_bytes())
        .await
        .unwrap();
    stalled.write_all(b"{\"profile\"").await.unwrap();
    let (took, said) = answer(&mut stalled, std::time::Duration::from_secs(10)).await;
    assert!(said.starts_with("HTTP/1.1 408"), "{said}");
    assert!(said.contains("request_timeout"), "{said}");
    assert!(
        took >= std::time::Duration::from_millis(400) && took < std::time::Duration::from_secs(5),
        "cut off after {took:?}"
    );
    assert_eq!(sessions(&server.a.app).await, 0, "a session was created");

    // 3000 bytes at about 2000 a second: past the half-second start, but
    // ahead of the time each 1000 bytes earns.
    let mut body = serde_json::to_string(&create_body()).unwrap();
    body.push_str(&" ".repeat(3000 - body.len()));
    let mut steady = tls_to(&server).await.unwrap();
    steady
        .write_all(post_head(&token, "/v1/sessions", body.len(), "steady-1").as_bytes())
        .await
        .unwrap();
    let started = std::time::Instant::now();
    for chunk in body.as_bytes().chunks(200) {
        steady.write_all(chunk).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let (_, said) = answer(&mut steady, std::time::Duration::from_secs(10)).await;
    assert!(
        started.elapsed() > std::time::Duration::from_secs(1),
        "the body arrived too fast to test anything"
    );
    assert!(said.starts_with("HTTP/1.1 201"), "{said}");
    assert_eq!(sessions(&server.a.app).await, 1);
}

/// One credential may have only so many requests in flight, counted while
/// their bodies arrive; one more is refused at once with rate_limited and a
/// Retry-After. Another credential is not held up, and a request finishing
/// gives its place back.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_credential_holds_no_more_requests_than_it_may_and_others_go_on() {
    use tokio::io::AsyncWriteExt;
    let server = Server::start_with(
        "mock",
        vec![],
        vec![],
        vec![
            "--max-in-flight-per-credential".into(),
            "2".into(),
            "--body-timeout-s".into(),
            "30".into(),
        ],
    );
    let token = server.tokens().0.to_owned();
    let mut held = Vec::new();
    for i in 0..2 {
        let mut s = tls_to(&server).await.unwrap();
        s.write_all(post_head(&token, "/v1/sessions", 500, &format!("held-key-{i}")).as_bytes())
            .await
            .unwrap();
        held.push(s);
    }
    // Both are counted once their heads are read; wait for that.
    let start = std::time::Instant::now();
    let refused = loop {
        match server.a.app.call("list_sessions", &[], None, None).await {
            Err(e) => break e,
            Ok(_) => {
                assert!(
                    start.elapsed() < std::time::Duration::from_secs(5),
                    "a third request was never refused"
                );
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        }
    };
    assert_eq!(code(&refused), ErrorCode::RateLimited, "{refused}");
    let ClientError::Api(e) = &refused else {
        panic!("{refused}")
    };
    assert_eq!(e.detail["limit"], "requests_in_flight", "{e:?}");
    assert_eq!(e.detail["max"], 2, "{e:?}");

    let mut raw = tls_to(&server).await.unwrap();
    raw.write_all(
        format!(
            "GET /v1/sessions HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {token}\r\nConnection: close\r\n\r\n"
        )
        .as_bytes(),
    )
    .await
    .unwrap();
    let (_, said) = answer(&mut raw, std::time::Duration::from_secs(5)).await;
    assert!(said.starts_with("HTTP/1.1 429"), "{said}");
    assert!(
        said.to_ascii_lowercase().contains("\r\nretry-after: 1\r\n"),
        "{said}"
    );

    // The other tenant's credential is untouched.
    assert_eq!(sessions(&server.b.app).await, 0);

    // One held request goes away; its place comes back.
    drop(held.pop());
    let start = std::time::Instant::now();
    while server
        .a
        .app
        .call("list_sessions", &[], None, None)
        .await
        .is_err()
    {
        assert!(
            start.elapsed() < std::time::Duration::from_secs(5),
            "the place of a request that ended was not given back"
        );
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

/// A credential sending faster than its rate, past its burst, is refused
/// with rate_limited, told how long to wait, and served again after that.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_credential_sending_too_fast_is_told_when_to_retry() {
    let server = Server::start_with(
        "mock",
        vec![],
        vec![],
        vec![
            "--credential-rate".into(),
            "2".into(),
            "--credential-burst".into(),
            "3".into(),
        ],
    );
    for _ in 0..3 {
        server
            .a
            .app
            .call("list_sessions", &[], None, None)
            .await
            .unwrap();
    }
    let refused = server
        .a
        .app
        .call("list_sessions", &[], None, None)
        .await
        .expect_err("a fourth request at once was served");
    assert_eq!(code(&refused), ErrorCode::RateLimited, "{refused}");
    let ClientError::Api(e) = &refused else {
        panic!("{refused}")
    };
    assert_eq!(e.detail["limit"], "request_rate", "{e:?}");
    let wait = e.detail["retry_after_ms"].as_u64().unwrap();
    assert!((1..=500).contains(&wait), "retry after {wait} ms");
    // The other credential has a bucket of its own.
    assert_eq!(sessions(&server.b.app).await, 0);
    tokio::time::sleep(std::time::Duration::from_millis(wait + 50)).await;
    assert_eq!(sessions(&server.a.app).await, 0);
}

/// A tenant at its quota is refused another session while another tenant
/// still creates them: by the default share of the session limit, and by a
/// quota the operator wrote into the applications file, which wins. Lowering
/// a quota closes nothing a tenant already holds; it refuses the next one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_tenant_at_its_quota_is_refused_and_another_is_not() {
    async fn create(app: &Client, key: &str) -> Result<(), ClientError> {
        app.call("create_session", &[], Some(create_body()), Some(key))
            .await
            .map(|_| ())
    }
    fn quota(e: &ClientError) -> u64 {
        assert_eq!(code(e), ErrorCode::ResourceExhausted, "{e}");
        let ClientError::Api(e) = e else {
            panic!("{e}")
        };
        assert_eq!(e.detail["limit"], "tenant_sessions", "{e:?}");
        e.detail["max"].as_u64().unwrap()
    }

    // Two tenants in the file and six sessions: three each, by default.
    let mut server = Server::start_with(
        "mock",
        vec![],
        vec![],
        vec!["--max-sessions".into(), "6".into()],
    );
    for k in ["quota-key-a1", "quota-key-a2", "quota-key-a3"] {
        create(&server.a.app, k).await.unwrap();
    }
    assert_eq!(
        quota(&create(&server.a.app, "quota-key-a4").await.unwrap_err()),
        3
    );
    create(&server.b.app, "quota-key-b1").await.unwrap();

    // The operator lowers tenant alpha to two; the file is read at start.
    let out = std::process::Command::new(BIN)
        .args(["set-tenant-quota", "--apps"])
        .arg(server.apps_file())
        .args(["--tenant", "ten_alpha", "--max-sessions", "2"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    server.restart();
    assert_eq!(
        sessions(&server.a.app).await,
        3,
        "a session alpha held was closed"
    );
    assert_eq!(
        quota(&create(&server.a.app, "quota-key-a5").await.unwrap_err()),
        2
    );
    // Beta keeps its default share.
    create(&server.b.app, "quota-key-b2").await.unwrap();
    create(&server.b.app, "quota-key-b3").await.unwrap();
    assert_eq!(
        quota(&create(&server.b.app, "quota-key-b4").await.unwrap_err()),
        3
    );
}
