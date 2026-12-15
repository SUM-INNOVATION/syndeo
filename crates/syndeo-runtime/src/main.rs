//! `syndeo-runtime`: the browser runtime server.

use clap::{Parser, Subcommand, ValueEnum};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use syndeo_runtime::auth::{AppFile, Auth};
use syndeo_runtime::engine::Engine;
use syndeo_runtime::runtime::{Config, Runtime};
use syndeo_runtime_core::ids::{ApplicationId, TenantId};

#[derive(Parser)]
#[command(version, about = "Isolated browser sessions behind a versioned API")]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

/// The engines this build can serve. There is no real browser backend yet
/// (ADR 0005), so the choice is explicit: nothing defaults to the mock.
#[derive(Clone, Copy, ValueEnum, PartialEq)]
enum EngineKind {
    /// The deterministic stand-in, for SDK and contract tests. Not a browser.
    Mock,
}

#[derive(Subcommand)]
enum Cmd {
    /// Serve the API.
    Serve {
        #[arg(long, default_value = "127.0.0.1:8700")]
        listen: SocketAddr,
        #[arg(long)]
        state_dir: PathBuf,
        /// The operator's application credentials (written by provision-app).
        #[arg(long)]
        apps: PathBuf,
        #[arg(long, value_enum)]
        engine: EngineKind,
        #[arg(long, requires = "tls_key")]
        tls_cert: Option<PathBuf>,
        #[arg(long, requires = "tls_cert")]
        tls_key: Option<PathBuf>,
        /// A non-public address:port sessions may reach (test fixtures,
        /// internal services). Repeatable.
        #[arg(long = "allow-private")]
        allow_private: Vec<SocketAddr>,
        #[arg(long, default_value_t = 16)]
        max_sessions: usize,
        /// Connections open at once [default: half the open-file limit].
        #[arg(long)]
        max_connections: Option<usize>,
        /// Seconds a connection has to send a request's headers.
        #[arg(long, default_value_t = 30.0)]
        header_timeout_s: f64,
        /// Write the bound address here once listening.
        #[arg(long)]
        ready_file: Option<PathBuf>,
    },
    /// Add an application credential and print its token once.
    ProvisionApp {
        #[arg(long)]
        apps: PathBuf,
        #[arg(long)]
        app: String,
        #[arg(long)]
        tenant: String,
        #[arg(long = "scope", required = true)]
        scopes: Vec<String>,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("SYNDEO_LOG")
                .unwrap_or_else(|_| "info".into()),
        )
        .with_writer(std::io::stderr)
        .init();
    match Cli::parse().command {
        Cmd::ProvisionApp {
            apps,
            app,
            tenant,
            scopes,
        } => {
            let mut file = AppFile::load(&apps)?;
            let app = ApplicationId::parse(&app)?;
            let tenant = TenantId::parse(&tenant)?;
            let token = file.provision(app, tenant, scopes)?;
            file.save(&apps)?;
            println!("{token}");
            Ok(())
        }
        Cmd::Serve {
            listen,
            state_dir,
            apps,
            engine,
            tls_cert,
            tls_key,
            allow_private,
            max_sessions,
            max_connections,
            header_timeout_s,
            ready_file,
        } => {
            let mut limits = syndeo_runtime::server::Limits::derived();
            if let Some(n) = max_connections {
                anyhow::ensure!(n > 0, "--max-connections must be at least 1");
                limits.max_connections = n;
            }
            limits.header_timeout = std::time::Duration::try_from_secs_f64(header_timeout_s)
                .ok()
                .filter(|d| !d.is_zero())
                .ok_or_else(|| anyhow::anyhow!("--header-timeout-s must be a positive number"))?;
            tracing::info!(
                max_connections = limits.max_connections,
                header_timeout_s = limits.header_timeout.as_secs_f64(),
                "connection limits"
            );
            if tls_cert.is_none() && !listen.ip().is_loopback() {
                anyhow::bail!("without TLS the runtime listens on loopback only");
            }
            let engine: Arc<dyn Engine> = match engine {
                EngineKind::Mock => {
                    tracing::warn!("serving the mock engine: no browser runs; results are not browser evidence");
                    Arc::new(syndeo_runtime::mock::MockEngine::default())
                }
            };
            let mut cfg = Config::new(state_dir);
            cfg.private_exceptions = allow_private;
            cfg.max_sessions = max_sessions;
            let auth = Arc::new(Auth::new(AppFile::load(&apps)?));
            let rt = Runtime::new(cfg, engine, auth)?;
            let tls = match (tls_cert, tls_key) {
                (Some(c), Some(k)) => Some(syndeo_runtime::server::load_tls(&c, &k)?),
                _ => None,
            };
            {
                let rt = rt.clone();
                tokio::spawn(async move {
                    let mut hourly = tokio::time::interval(std::time::Duration::from_secs(3600));
                    hourly.tick().await; // the first tick is now; startup already pruned
                    loop {
                        hourly.tick().await;
                        rt.prune_audit();
                    }
                });
            }
            let listener = tokio::net::TcpListener::bind(listen).await?;
            let bound = listener.local_addr()?;
            tracing::info!(%bound, tls = tls.is_some(), "listening");
            if let Some(f) = ready_file {
                std::fs::write(f, bound.to_string())?;
            }
            let shutdown = async {
                let mut term =
                    tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                        .expect("signal");
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => {}
                    _ = term.recv() => {}
                }
            };
            syndeo_runtime::server::serve(rt.clone(), listener, tls, limits, shutdown).await;
            rt.shutdown().await;
            Ok(())
        }
    }
}
