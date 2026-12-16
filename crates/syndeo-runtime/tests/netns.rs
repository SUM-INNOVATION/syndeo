//! A session's network namespace (Linux): a process inside reaches its own
//! session's egress proxy and, through it, what the session allows, and
//! nothing else. Run on Linux CI; it needs unprivileged user namespaces
//! (`docs/runtime/deployment.md`).

#![cfg(target_os = "linux")]

mod support;

use serde_json::Value;
use std::net::SocketAddr;
use std::process::Command;
use std::time::Duration;
use support::*;
use syndeo_runtime::egress::{Egress, EgressPolicy, OriginPattern};
use syndeo_runtime::netns::SessionNet;
use syndeo_runtime_core::control::Phase;
use syndeo_runtime_core::model::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const HELPER: &str = env!("CARGO_BIN_EXE_syndeo-runtime");

/// Run inside the namespace: what can it reach?
const PROBE: &str = r#"
import json, os, socket, sys

def connect(host, port):
    s = socket.socket()
    s.settimeout(3)
    try:
        s.connect((host, port))
        return "connected"
    except OSError as e:
        return "refused" if e.errno == 111 else ("unreachable" if e.errno == 101 else "errno %s" % e.errno)
    finally:
        s.close()

def get_via(proxy, url):
    s = socket.create_connection(("127.0.0.1", proxy), timeout=5)
    host = url.split("/")[2]
    s.sendall(("GET %s HTTP/1.1\r\nHost: %s\r\nConnection: close\r\n\r\n" % (url, host)).encode())
    out = b""
    while True:
        b = s.recv(4096)
        if not b:
            break
        out += b
    return out.decode(errors="replace")

own, other, site = int(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3])
print(json.dumps({
    "uid": os.getuid(),
    "net": os.readlink("/proc/self/ns/net"),
    # Asked of its own namespace (netlink). /sys/class/net would show the
    # devices of whoever mounted /sys.
    "interfaces": sorted(name for _, name in socket.if_nameindex()),
    "own_proxy": connect("127.0.0.1", own),
    "other_proxy": connect("127.0.0.1", other),
    "host_site": connect("127.0.0.1", site),
    "network": connect("192.0.2.1", 80),
    "through_proxy": get_via(own, "http://127.0.0.1:%d/x" % site),
}))
"#;

async fn site() -> SocketAddr {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let (mut s, _) = l.accept().await.unwrap();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf).await;
                let _ = s
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nsite",
                    )
                    .await;
            });
        }
    });
    addr
}

/// A namespace whose proxy port differs from `avoid`: ports are per
/// namespace, so two can be equal, and then reaching "the other" would
/// prove nothing.
fn namespace_avoiding(avoid: &[u16]) -> SessionNet {
    for _ in 0..20 {
        let n = SessionNet::create(HELPER.as_ref()).expect("a session namespace");
        if !avoid.contains(&n.addr().port()) {
            return n;
        }
    }
    panic!("no free distinct port");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_process_in_a_session_namespace_reaches_its_own_proxy_and_nothing_else() {
    let site = site().await;
    let mut a = namespace_avoiding(&[site.port()]);
    let b = namespace_avoiding(&[site.port(), a.addr().port()]);
    let policy = EgressPolicy {
        allow: vec![OriginPattern::parse(&format!("http://{site}")).unwrap()],
        deny: vec![],
        private_exceptions: vec![site],
    };
    let own = a.addr().port();
    let listener = a.take_listener().unwrap();
    let a = std::sync::Arc::new(a);
    let _egress = Egress::serve(listener, policy, 64, Some(a.clone())).unwrap();

    let mut probe = Command::new("python3");
    probe.args([
        "-I",
        "-c",
        PROBE,
        &own.to_string(),
        &b.addr().port().to_string(),
        &site.port().to_string(),
    ]);
    a.enter(&mut probe);
    let out = tokio::task::spawn_blocking(move || probe.output())
        .await
        .unwrap()
        .expect("the probe runs");
    assert!(
        out.status.success(),
        "probe: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let seen: Value = serde_json::from_slice(&out.stdout).unwrap();
    println!("{seen:#}");

    let uid = unsafe { libc::geteuid() };
    assert_eq!(seen["uid"], uid, "the same user inside, not root");
    let host_net = std::fs::read_link("/proc/self/ns/net").unwrap();
    assert_ne!(
        seen["net"].as_str().unwrap(),
        host_net.to_str().unwrap(),
        "a namespace of its own"
    );
    assert_eq!(
        seen["interfaces"],
        serde_json::json!(["lo"]),
        "loopback only"
    );
    assert_eq!(seen["own_proxy"], "connected");
    assert_eq!(seen["other_proxy"], "refused", "another session's proxy");
    assert_eq!(seen["host_site"], "refused", "the host's loopback");
    assert_eq!(seen["network"], "unreachable", "the network");
    let through = seen["through_proxy"].as_str().unwrap();
    assert!(
        through.starts_with("HTTP/1.1 200") && through.ends_with("site"),
        "through its own proxy: {through}"
    );
}

/// The runtime runs with a namespace per session: sessions start and are
/// deleted as without one.
#[tokio::test(flavor = "multi_thread")]
async fn the_runtime_makes_a_namespace_per_session_when_told_to() {
    let server = Server::start_with(
        "mock",
        vec![],
        vec![],
        vec!["--network-isolation".into(), "namespace".into()],
    );
    let app = &server.a.app;
    let mut ids = Vec::new();
    for _ in 0..3 {
        let info = app
            .create_session(&CreateSession {
                profile: ProfileKind::Ephemeral,
                viewport: Viewport::default(),
                network: NetworkPolicy {
                    allow_origins: vec!["https://forms.example".into()],
                    deny_origins: vec![],
                    downloads: false,
                },
                label: Some("netns".into()),
                locale: None,
                idle_timeout_s: None,
                open: true,
            })
            .await
            .unwrap();
        assert_eq!(info.lifecycle, Lifecycle::Running);
        assert_eq!(info.control.phase, Phase::Paused);
        ids.push(info.id);
    }
    for id in &ids {
        app.delete_session(id).await.unwrap();
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
}
