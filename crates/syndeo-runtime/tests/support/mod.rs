//! Test harness: the runtime as an external process over TLS, two tenants,
//! and a synthetic website. Nothing here touches a personal browser profile:
//! every browser gets a fresh profile under a temporary directory.

#![allow(dead_code)]

pub mod fixture;
pub mod tls;

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use syndeo_runtime_client::Client;
use syndeo_runtime_core::ids::{ActorId, SessionId};
use syndeo_runtime_core::model::*;

pub const BIN: &str = env!("CARGO_BIN_EXE_syndeo-runtime");

pub struct Tenant {
    pub app: Client,
}

/// The certificate the runtime serves, its key, and the CA a client trusts
/// for it.
pub struct Identity {
    pub cert_pem: String,
    pub key_pem: String,
    pub ca_pem: String,
}

pub struct Server {
    child: Option<Child>,
    pub dir: tempfile::TempDir,
    pub base: String,
    pub ca: Vec<u8>,
    pub a: Tenant,
    pub b: Tenant,
    engine: String,
    allow_private: Vec<SocketAddr>,
    tokens: (String, String),
    /// Extra environment for the runtime process.
    env: Vec<(String, String)>,
    /// Extra arguments to `serve`.
    args: Vec<String>,
}

const APP_SCOPES: &[&str] = &[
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

fn provision(apps: &Path, app: &str, tenant: &str) -> String {
    let mut cmd = Command::new(BIN);
    cmd.args(["provision-app", "--apps"])
        .arg(apps)
        .args(["--app", app, "--tenant", tenant]);
    for s in APP_SCOPES {
        cmd.args(["--scope", s]);
    }
    let out = cmd.output().expect("provision-app");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

impl Server {
    pub fn start(engine: &str, allow_private: Vec<SocketAddr>) -> Server {
        Self::start_with_env(engine, allow_private, Vec::new())
    }

    /// Start the runtime with extra environment variables (for the
    /// fault-injection hooks of test builds).
    #[allow(dead_code)]
    pub fn start_with_env(
        engine: &str,
        allow_private: Vec<SocketAddr>,
        env: Vec<(String, String)>,
    ) -> Server {
        Self::start_with(engine, allow_private, env, Vec::new())
    }

    /// Start the runtime with extra environment variables and extra
    /// arguments to `serve`.
    #[allow(dead_code)]
    pub fn start_with(
        engine: &str,
        allow_private: Vec<SocketAddr>,
        env: Vec<(String, String)>,
        args: Vec<String>,
    ) -> Server {
        let cert = rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_string()]).unwrap();
        let identity = Identity {
            cert_pem: cert.cert.pem(),
            key_pem: cert.signing_key.serialize_pem(),
            ca_pem: cert.cert.pem(),
        };
        Self::start_with_identity(engine, allow_private, env, args, identity)
    }

    /// Start the runtime serving `identity`'s certificate.
    #[allow(dead_code)]
    pub fn start_with_identity(
        engine: &str,
        allow_private: Vec<SocketAddr>,
        env: Vec<(String, String)>,
        args: Vec<String>,
        identity: Identity,
    ) -> Server {
        let dir = tempfile::tempdir().unwrap();
        let apps = dir.path().join("apps.json");
        let ta = provision(&apps, "app_alpha", "ten_alpha");
        let tb = provision(&apps, "app_beta", "ten_beta");
        std::fs::write(dir.path().join("cert.pem"), &identity.cert_pem).unwrap();
        std::fs::write(dir.path().join("key.pem"), &identity.key_pem).unwrap();
        let ca = identity.ca_pem.into_bytes();
        let mut s = Server {
            child: None,
            dir,
            base: String::new(),
            ca: ca.clone(),
            a: Tenant {
                app: Client::with_ca("https://127.0.0.1:1", &ta, &ca).unwrap(),
            },
            b: Tenant {
                app: Client::with_ca("https://127.0.0.1:1", &tb, &ca).unwrap(),
            },
            engine: engine.to_owned(),
            allow_private,
            tokens: (ta, tb),
            env,
            args,
        };
        s.spawn();
        s
    }

    fn spawn(&mut self) {
        let ready = self.dir.path().join("ready");
        let _ = std::fs::remove_file(&ready);
        let state = self.dir.path().join("state");
        let mut cmd = Command::new(BIN);
        cmd.args(["serve", "--listen", "127.0.0.1:0", "--engine", &self.engine])
            .arg("--state-dir")
            .arg(&state)
            .arg("--apps")
            .arg(self.dir.path().join("apps.json"))
            .arg("--tls-cert")
            .arg(self.dir.path().join("cert.pem"))
            .arg("--tls-key")
            .arg(self.dir.path().join("key.pem"))
            .arg("--ready-file")
            .arg(&ready)
            .stdout(Stdio::null())
            .stderr(Stdio::inherit());
        for a in &self.allow_private {
            cmd.arg("--allow-private").arg(a.to_string());
        }
        for (k, v) in &self.env {
            cmd.env(k, v);
        }
        cmd.args(&self.args);
        self.child = Some(cmd.spawn().expect("serve"));
        let start = Instant::now();
        let addr = loop {
            if let Ok(a) = std::fs::read_to_string(&ready) {
                if !a.is_empty() {
                    break a;
                }
            }
            assert!(
                start.elapsed() < Duration::from_secs(30),
                "runtime did not start"
            );
            std::thread::sleep(Duration::from_millis(50));
        };
        self.base = format!("https://{addr}");
        self.a.app = Client::with_ca(&self.base, &self.tokens.0, &self.ca).unwrap();
        self.b.app = Client::with_ca(&self.base, &self.tokens.1, &self.ca).unwrap();
    }

    /// The two tenants' application tokens, for raw requests.
    pub fn tokens(&self) -> (&str, &str) {
        (&self.tokens.0, &self.tokens.1)
    }

    /// The applications file the runtime reads when it starts.
    pub fn apps_file(&self) -> PathBuf {
        self.dir.path().join("apps.json")
    }

    /// Stop the runtime process (SIGTERM, as an operator would) and start it
    /// again on the same state.
    pub fn restart(&mut self) {
        self.stop();
        self.spawn();
    }

    /// Kill the runtime process without warning.
    pub fn kill(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    pub fn start_again(&mut self) {
        self.spawn();
    }

    pub fn stop(&mut self) {
        if let Some(mut c) = self.child.take() {
            unsafe {
                libc::kill(c.id() as i32, libc::SIGTERM);
            }
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(20) {
                if let Ok(Some(_)) = c.try_wait() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    pub fn state_dir(&self) -> PathBuf {
        self.dir.path().join("state")
    }

    pub fn audit_log(&self) -> String {
        std::fs::read_to_string(self.state_dir().join("audit.jsonl")).unwrap_or_default()
    }

    /// Mint an agent or human token for tenant A.
    pub async fn actor(
        &self,
        kind: ActorKind,
        actor: &str,
        scopes: &[&str],
        sessions: Option<Vec<SessionId>>,
    ) -> Client {
        let t = self
            .a
            .app
            .issue_actor_token(&IssueActorToken {
                kind,
                actor: ActorId::parse(actor).unwrap(),
                scopes: scopes.iter().map(|s| s.to_string()).collect(),
                sessions,
                ttl_s: 3600,
            })
            .await
            .unwrap();
        self.a.app.as_token(&t.token)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop();
    }
}

pub const AGENT_SCOPES: &[&str] = &[
    "sessions:read",
    "browser:navigate",
    "browser:observe",
    "browser:interact",
    "media:view",
    "control",
];
pub const HUMAN_SCOPES: &[&str] = &[
    "sessions:read",
    "browser:navigate",
    "browser:observe",
    "browser:interact",
    "media:view",
    "control",
];

pub async fn eventually<F, Fut>(what: &str, timeout: Duration, mut f: F)
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = bool>,
{
    let start = Instant::now();
    while start.elapsed() < timeout {
        if f().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("timed out waiting for {what}");
}

/// A TCP relay in front of the runtime, standing in for a network that can
/// fail: [`Relay::sever`] cuts every connection through it, and while it is
/// down it closes new connections at once.
pub struct Relay {
    pub addr: SocketAddr,
    down: std::sync::Arc<std::sync::atomic::AtomicBool>,
    open: std::sync::Arc<std::sync::Mutex<Vec<tokio::task::JoinHandle<()>>>>,
    accept: tokio::task::JoinHandle<()>,
}

impl Relay {
    pub async fn start(target: &str) -> Relay {
        use std::sync::atomic::Ordering;
        let target: SocketAddr = target
            .trim_start_matches("https://")
            .parse()
            .expect("the runtime's address");
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let down = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let open = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let (d, o) = (down.clone(), open.clone());
        let accept = tokio::spawn(async move {
            while let Ok((mut client, _)) = listener.accept().await {
                if d.load(Ordering::SeqCst) {
                    drop(client);
                    continue;
                }
                let task = tokio::spawn(async move {
                    if let Ok(mut server) = tokio::net::TcpStream::connect(target).await {
                        let _ = tokio::io::copy_bidirectional(&mut client, &mut server).await;
                    }
                });
                o.lock().unwrap().push(task);
            }
        });
        Relay {
            addr,
            down,
            open,
            accept,
        }
    }

    /// The runtime's address, through the relay.
    pub fn base(&self) -> String {
        format!("https://{}", self.addr)
    }

    /// Cut every connection through the relay, as a failed network would.
    pub fn sever(&self) {
        for task in self.open.lock().unwrap().drain(..) {
            task.abort();
        }
    }

    /// While down, new connections are closed at once.
    pub fn set_down(&self, down: bool) {
        self.down.store(down, std::sync::atomic::Ordering::SeqCst);
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.accept.abort();
        self.sever();
    }
}

/// Read a PNG as the synthetic frame source writes it (8-bit RGB, no
/// filtering), checking every chunk's checksum. Returns width, height and
/// pixels.
pub fn png_pixels(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "PNG signature");
    let (mut at, mut size, mut idat) = (8, (0u32, 0u32), Vec::new());
    loop {
        let len = u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let body = &bytes[at + 4..at + 8 + len];
        let crc = u32::from_be_bytes(bytes[at + 8 + len..at + 12 + len].try_into().unwrap());
        assert_eq!(crc32fast::hash(body), crc, "chunk checksum");
        match &body[..4] {
            b"IHDR" => {
                size = (
                    u32::from_be_bytes(body[4..8].try_into().unwrap()),
                    u32::from_be_bytes(body[8..12].try_into().unwrap()),
                );
                assert_eq!(&body[12..17], &[8, 2, 0, 0, 0], "8-bit RGB");
            }
            b"IDAT" => idat.extend_from_slice(&body[4..]),
            b"IEND" => break,
            other => panic!("unexpected chunk {other:?}"),
        }
        at += 12 + len;
    }
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&idat).unwrap();
    let row = size.0 as usize * 3;
    let mut rgb = Vec::with_capacity(row * size.1 as usize);
    for line in raw.chunks_exact(row + 1) {
        assert_eq!(line[0], 0, "filter type");
        rgb.extend_from_slice(&line[1..]);
    }
    assert_eq!(rgb.len(), row * size.1 as usize);
    (size.0, size.1, rgb)
}
