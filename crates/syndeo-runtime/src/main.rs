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

/// How each session's browser is kept to its egress proxy.
#[derive(Clone, Copy, ValueEnum, PartialEq, Debug)]
enum NetworkIsolation {
    /// The proxy listens on the host's loopback, and the engine is trusted
    /// to use it. Enough for the mock, which opens no connections.
    None,
    /// Each session gets its own network namespace, whose only way out is
    /// its proxy (Linux, with unprivileged user namespaces allowed).
    Namespace,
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
        /// Seconds a request body has to start arriving; it earns a second
        /// more for every --body-min-rate bytes received (mod_reqtimeout's
        /// body=20,MinRate=500).
        #[arg(long, default_value_t = 20.0)]
        body_timeout_s: f64,
        /// Bytes a second a request body must keep up.
        #[arg(long, default_value_t = 500)]
        body_min_rate: u64,
        /// Sessions a tenant without a quota of its own may hold [default:
        /// --max-sessions shared evenly among the tenants in --apps, rounded
        /// up].
        #[arg(long)]
        max_sessions_per_tenant: Option<usize>,
        /// Requests one credential may have in flight [default: twice
        /// --max-sessions]. Provisional: not yet sized from an engine.
        #[arg(long)]
        max_in_flight_per_credential: Option<usize>,
        /// Requests a second one credential may send, sustained.
        /// Provisional: not yet sized from an engine.
        #[arg(long, default_value_t = 50.0)]
        credential_rate: f64,
        /// Requests one credential may send at once after a quiet spell.
        #[arg(long, default_value_t = 100.0)]
        credential_burst: f64,
        /// Connections each session's egress proxy holds at once [default:
        /// an eighth of the open-file limit shared among --max-sessions, at
        /// most 256].
        #[arg(long)]
        egress_connections: Option<usize>,
        /// How each session's browser is kept to its egress proxy.
        #[arg(long, value_enum, default_value_t = NetworkIsolation::None)]
        network_isolation: NetworkIsolation,
        /// Write the bound address here once listening.
        #[arg(long)]
        ready_file: Option<PathBuf>,
    },
    /// Give a tenant a session quota of its own, in the applications file.
    /// The server reads it when it starts.
    SetTenantQuota {
        #[arg(long)]
        apps: PathBuf,
        #[arg(long)]
        tenant: String,
        #[arg(long)]
        max_sessions: usize,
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

fn main() -> anyhow::Result<()> {
    // The namespace helper must start with one thread: a process with more
    // is refused a new user namespace. So it runs before tokio starts.
    if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new(syndeo_runtime::netns::HELPER_ARG))
    {
        return syndeo_runtime::netns::helper_main().map_err(Into::into);
    }
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(run())
}

async fn run() -> anyhow::Result<()> {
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
        Cmd::SetTenantQuota {
            apps,
            tenant,
            max_sessions,
        } => {
            let mut file = AppFile::load(&apps)?;
            file.set_tenant_quota(TenantId::parse(&tenant)?, max_sessions)?;
            file.save(&apps)?;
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
            body_timeout_s,
            body_min_rate,
            max_sessions_per_tenant,
            max_in_flight_per_credential,
            credential_rate,
            credential_burst,
            egress_connections,
            network_isolation,
            ready_file,
        } => {
            match syndeo_runtime::util::raise_open_file_limit() {
                Ok((before, after)) => {
                    tracing::info!(before, after, "open-file limit raised to the hard limit")
                }
                Err(e) => tracing::warn!(error = %e, "could not raise the open-file limit"),
            }
            let positive = |seconds: f64, flag: &str| {
                std::time::Duration::try_from_secs_f64(seconds)
                    .ok()
                    .filter(|d| !d.is_zero())
                    .ok_or_else(|| anyhow::anyhow!("--{flag} must be a positive number"))
            };
            anyhow::ensure!(max_sessions > 0, "--max-sessions must be at least 1");
            let mut limits = syndeo_runtime::server::Limits::derived();
            if let Some(n) = max_connections {
                anyhow::ensure!(n > 0, "--max-connections must be at least 1");
                limits.max_connections = n;
            }
            limits.header_timeout = positive(header_timeout_s, "header-timeout-s")?;
            limits.body_timeout = positive(body_timeout_s, "body-timeout-s")?;
            anyhow::ensure!(body_min_rate > 0, "--body-min-rate must be at least 1");
            limits.body_min_rate = body_min_rate;
            limits.credential.in_flight = max_in_flight_per_credential.unwrap_or(2 * max_sessions);
            anyhow::ensure!(
                limits.credential.in_flight > 0,
                "--max-in-flight-per-credential must be at least 1"
            );
            anyhow::ensure!(
                credential_rate.is_finite() && credential_rate > 0.0,
                "--credential-rate must be a positive number"
            );
            anyhow::ensure!(
                credential_burst.is_finite() && credential_burst >= 1.0,
                "--credential-burst must be at least 1"
            );
            limits.credential.rate = credential_rate;
            limits.credential.burst = credential_burst;
            // Each egress connection holds two descriptors, the browser's and
            // the network's; an eighth of the limit is a quarter of them,
            // shared among the sessions. Half goes to API connections, and
            // the rest to browsers, state and the audit log.
            let files = syndeo_runtime::util::open_file_limit();
            let egress_connections =
                egress_connections.unwrap_or((files / 8 / max_sessions).clamp(1, 256));
            anyhow::ensure!(
                egress_connections > 0,
                "--egress-connections must be at least 1"
            );
            if egress_connections < 32 {
                tracing::warn!(
                    egress_connections,
                    open_file_limit = files,
                    "each session's egress proxy may hold only this many connections; raise the \
                     open-file limit (LimitNOFILE) or lower --max-sessions"
                );
            }
            tracing::info!(
                max_connections = limits.max_connections,
                header_timeout_s = limits.header_timeout.as_secs_f64(),
                body_timeout_s = limits.body_timeout.as_secs_f64(),
                body_min_rate = limits.body_min_rate,
                in_flight_per_credential = limits.credential.in_flight,
                credential_rate = limits.credential.rate,
                credential_burst = limits.credential.burst,
                egress_connections,
                "limits"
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
            let file = AppFile::load(&apps)?;
            let mut cfg = Config::new(state_dir);
            if network_isolation == NetworkIsolation::Namespace {
                let helper = std::env::current_exe()?;
                // Fail at start, not at the first session, where namespaces
                // are not allowed.
                syndeo_runtime::netns::SessionNet::create(&helper)
                    .map_err(|e| anyhow::anyhow!("--network-isolation namespace: {e}"))?;
                cfg.network_helper = Some(helper);
            }
            tracing::info!(?network_isolation, "network isolation");
            cfg.private_exceptions = allow_private;
            cfg.max_sessions = max_sessions;
            cfg.egress_connections = egress_connections;
            cfg.default_tenant_sessions = match max_sessions_per_tenant {
                Some(n) => {
                    anyhow::ensure!(n > 0, "--max-sessions-per-tenant must be at least 1");
                    n
                }
                None => max_sessions.div_ceil(file.tenant_ids().len().max(1)),
            };
            cfg.tenant_sessions = file
                .tenants
                .iter()
                .map(|t| (t.id.clone(), t.max_sessions))
                .collect();
            tracing::info!(
                max_sessions,
                default_tenant_sessions = cfg.default_tenant_sessions,
                tenants_with_quotas = cfg.tenant_sessions.len(),
                "session limits"
            );
            let auth = Arc::new(Auth::new(file));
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
