//! Resource measurements under a representative workload, written as JSON.
//!
//! This is a harness, not a test of a threshold: it records what one, two,
//! four and eight concurrent real-browser sessions cost on the machine it
//! runs on, and asserts only that the measurements exist. Results go to
//! `$SYNDEO_BENCH_OUT` (a file path). Needs a real engine in
//! `SYNDEO_BROWSER_ENGINE` (never `mock`; none is permitted yet, ADR 0005);
//! run with `--ignored --nocapture`.
//!
//! The workload per session: start the session; navigate the synthetic
//! form; type into two fields; read both back; keep a 10 fps live view open
//! for `SYNDEO_BENCH_HOLD_S` seconds (default 10) while a viewer counts the
//! frames; then sample memory and CPU per session from `/proc`.

mod support;

use futures::StreamExt;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use support::fixture;
use support::*;
use syndeo_runtime_client::Client;
use syndeo_runtime_core::ids::{ActorId, SessionId};
use syndeo_runtime_core::model::*;

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let i = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[i]
}

fn summary(mut v: Vec<f64>) -> Value {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    json!({
        "n": v.len(),
        "min": v.first(),
        "p50": percentile(&v, 0.5),
        "p95": percentile(&v, 0.95),
        "max": v.last(),
    })
}

fn host() -> Value {
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let meminfo = read("/proc/meminfo");
    let field = |name: &str| {
        meminfo
            .lines()
            .find(|l| l.starts_with(name))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse::<u64>().ok())
    };
    let cpu_model = read("/proc/cpuinfo")
        .lines()
        .find(|l| l.starts_with("model name") || l.starts_with("CPU part"))
        .map(|l| l.split(':').nth(1).unwrap_or("").trim().to_owned());
    json!({
        "arch": std::env::consts::ARCH,
        "os": std::env::consts::OS,
        "kernel": read("/proc/sys/kernel/osrelease").trim(),
        "cpus": std::thread::available_parallelism().map(|n| n.get()).ok(),
        "cpu_model": cpu_model,
        "mem_total_kib": field("MemTotal:"),
        "mem_available_kib_before": field("MemAvailable:"),
        "runner": std::env::var("RUNNER_NAME").ok(),
        "image": std::env::var("ImageOS").ok(),
    })
}

struct One {
    session: SessionId,
    start_ms: f64,
    ops_ms: Vec<(String, f64)>,
    frames: u64,
}

async fn one_session(server: &Server, site: &fixture::Fixture, n: usize, hold: Duration) -> One {
    let app = server.a.app.clone();
    let t = Instant::now();
    let s = app
        .create_session(&CreateSession {
            profile: ProfileKind::Ephemeral,
            viewport: Viewport::default(),
            network: NetworkPolicy {
                allow_origins: vec![site.origin()],
                deny_origins: vec![],
                downloads: false,
            },
            label: Some(format!("bench-{n}")),
            locale: Some("en-US".into()),
            idle_timeout_s: None,
            open: true,
        })
        .await
        .unwrap()
        .id;
    let start_ms = t.elapsed().as_secs_f64() * 1000.0;
    let actor = format!("act_bench{n}");
    let agent = server
        .actor(
            ActorKind::Agent,
            &actor,
            AGENT_SCOPES,
            Some(vec![s.clone()]),
        )
        .await;
    let epoch = app
        .assign(&s, &ActorId::parse(&actor).unwrap())
        .await
        .unwrap()
        .control
        .epoch;
    let mut ops = Vec::new();
    let mut timed = |name: &str, since: Instant| {
        ops.push((name.to_owned(), since.elapsed().as_secs_f64() * 1000.0))
    };

    let t = Instant::now();
    agent.navigate(&s, epoch, &site.url("/form")).await.unwrap();
    timed("navigate", t);
    let t = Instant::now();
    let fields = agent.fields(&s).await.unwrap().fields;
    timed("inspect_fields", t);
    let by = |label: &str| {
        fields
            .iter()
            .find(|f| {
                f.label
                    .as_deref()
                    .map(|l| l.contains(label))
                    .unwrap_or(false)
            })
            .unwrap()
            .element
            .clone()
    };
    let (name, email) = (by("Full name"), by("Email"));
    let t = Instant::now();
    agent
        .type_text(&s, epoch, &name, "Benchmark Person", false)
        .await
        .unwrap();
    timed("type_16_chars", t);
    let t = Instant::now();
    agent
        .type_text(&s, epoch, &email, "bench@example.test", false)
        .await
        .unwrap();
    timed("type_18_chars", t);
    let t = Instant::now();
    agent.read_field(&s, &name).await.unwrap();
    timed("read_field", t);
    let t = Instant::now();
    agent
        .call(
            "capture_view",
            &[("session", s.as_str())],
            Some(json!({})),
            None,
        )
        .await
        .unwrap();
    timed("capture_view", t);

    let ticket = agent.start_stream(&s, 10).await.unwrap();
    let mut events = Box::pin(agent.events(&ticket.events_path).await.unwrap());
    let until = Instant::now() + hold;
    let mut frames = 0u64;
    while let Ok(Some(ev)) = tokio::time::timeout_at(until.into(), events.next()).await {
        if let Ok(StreamMessage::Frame { .. }) = ev {
            frames += 1;
        }
    }
    One {
        session: s,
        start_ms,
        ops_ms: ops,
        frames,
    }
}

async fn usage(app: &Client) -> ResourceUsage {
    app.call("get_resource_usage", &[], None, None)
        .await
        .unwrap()
        .into()
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "blocked: no permitted browser backend (ADR 0005); set SYNDEO_BROWSER_ENGINE and SYNDEO_BENCH_OUT"]
async fn resource_profile() {
    let engine = std::env::var("SYNDEO_BROWSER_ENGINE")
        .expect("SYNDEO_BROWSER_ENGINE must name a real browser engine");
    assert_ne!(
        engine, "mock",
        "the mock is not a browser; it has nothing to measure"
    );
    let out =
        std::env::var("SYNDEO_BENCH_OUT").expect("SYNDEO_BENCH_OUT must name the result file");
    let hold = Duration::from_secs(
        std::env::var("SYNDEO_BENCH_HOLD_S")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(10),
    );
    let counts: Vec<usize> = std::env::var("SYNDEO_BENCH_SESSIONS")
        .ok()
        .map(|v| v.split(',').filter_map(|n| n.trim().parse().ok()).collect())
        .unwrap_or_else(|| vec![1, 2, 4, 8]);

    let site = fixture::start("http://127.0.0.1:9").await;
    let mut runs = Vec::new();
    let host_before = host();
    for &n in &counts {
        let server = Server::start(&engine, vec![site.addr]);
        let version: Value = server
            .a
            .app
            .call("get_runtime_version", &[], None, None)
            .await
            .unwrap()
            .body;
        let wall = Instant::now();
        let results =
            futures::future::join_all((0..n).map(|i| one_session(&server, &site, i, hold))).await;
        let wall_ms = wall.elapsed().as_secs_f64() * 1000.0;
        let u = usage(&server.a.app).await;
        let info = server.a.app.get_session(&results[0].session).await.unwrap();
        assert!(
            info.engine.sandboxed,
            "measurements are only meaningful with the sandbox on"
        );
        let per: Vec<Value> = results
            .iter()
            .map(|r| {
                let m = u.sessions.iter().find(|x| x.session == r.session).expect("usage for every session");
                json!({
                    "start_ms": r.start_ms,
                    "ops_ms": r.ops_ms.iter().map(|(k, v)| json!({"op": k, "ms": v})).collect::<Vec<_>>(),
                    "frames_in_hold": r.frames,
                    "processes": m.processes,
                    "pss_kib": m.pss_kib,
                    "rss_kib": m.rss_kib,
                    "cpu_ms": m.cpu_ms,
                    "profile_bytes": m.profile_bytes,
                })
            })
            .collect();
        let pss: Vec<f64> = u
            .sessions
            .iter()
            .filter_map(|m| m.pss_kib)
            .map(|v| v as f64)
            .collect();
        let total_pss: f64 = pss.iter().sum();
        let mut op_names: Vec<String> = results
            .iter()
            .flat_map(|r| r.ops_ms.iter().map(|(k, _)| k.clone()))
            .collect();
        op_names.sort();
        op_names.dedup();
        let ops: serde_json::Map<String, Value> = op_names
            .iter()
            .map(|name| {
                let v = results
                    .iter()
                    .flat_map(|r| r.ops_ms.iter().filter(|(k, _)| k == name).map(|(_, v)| *v))
                    .collect();
                (name.clone(), summary(v))
            })
            .collect();
        let run = json!({
            "sessions": n,
            "engine": info.engine,
            "runtime": version,
            "wall_ms": wall_ms,
            "start_ms": summary(results.iter().map(|r| r.start_ms).collect()),
            "ops_ms": ops,
            "frames_per_s": summary(results.iter().map(|r| r.frames as f64 / hold.as_secs_f64()).collect()),
            "pss_kib_per_session": summary(pss),
            "pss_kib_total": total_pss,
            "host_memory_available_kib_after": u.host_memory_available_kib,
            "per_session": per,
        });
        eprintln!(
            "{n} session(s): {}",
            serde_json::to_string(&run["pss_kib_per_session"]).unwrap()
        );
        runs.push(run);
        drop(server);
        // Let the process trees exit before the next run measures the host.
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    let doc = json!({
        "schema": "syndeo-runtime-bench/1",
        "hold_s": hold.as_secs(),
        "host": host_before,
        "runs": runs,
        "notes": "Ephemeral profiles, 1280x800 viewport, sandbox verified on; PSS from /proc/<pid>/smaps_rollup summed over each session's process group.",
    });
    std::fs::write(&out, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
    eprintln!("wrote {out}");
}
