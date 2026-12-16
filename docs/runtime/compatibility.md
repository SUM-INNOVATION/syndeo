# Compatibility matrix

## The macOS desktop product is unchanged

| Surface | Change on this branch | Evidence |
|---|---|---|
| Syndeo.app, `syndeo-webkit`, desktop control socket and MCP, consent prompt | none | no files under those crates changed (`git diff --stat 83e1814` lists only the runtime crates, `syndeo-reach`, `syndeo-net/src/reach.rs`, `syndeo-net/Cargo.toml`, root `Cargo.toml`/`Cargo.lock`, docs and CI) |
| `syndeo-net` | `reach` now re-exports `syndeo-reach`: the same file moved; same API path `syndeo_net::reach::is_public` | `syndeo-net` builds and its tests pass (`engineering-log.md`) |
| Dependencies | patch updates: serde 1.0.229→1.0.230, serde_json 1.0.151→1.0.157, url 2.5.8→2.5.9, pin-project-lite 0.2.17→0.2.19, form_urlencoded 1.2.2→1.2.3. Compared record by record with `83e1814`, the lock file changes nothing else: no other record's version or edges (two edges a `cargo update` re-picked were restored) | workspace build and clippy clean; workspace tests (`engineering-log.md`) |
| Release workflow, packaging, signing | none | `ci/check-workflows.py` still passes |

## Runtime platforms

| Platform | Runtime builds | Mock engine | Real browser engine | Sandbox verification |
|---|---|---|---|---|
| Linux x86-64 (glibc) | CI (`ci.yml`, ubuntu-22.04; `runtime-linux` reproducibility on 24.04) | CI | **none permitted** (ADR 0005) | `/proc` seccomp + PID namespace (`procs.rs`) |
| Linux ARM64 (glibc) | CI (`runtime-linux`, `ubuntu-24.04-arm`) | CI | none permitted | same |
| macOS arm64 (development) | **yes**, built and tested here | **yes**, contract-tested here | — | no `/proc`: verification fails closed |
| Windows | not built | — | — | — (#17 covers the desktop product) |

## Engine versions

No engine is chosen (ADR 0005), so none is pinned. Whichever is permitted
must come from a source with security support and be pinned and verified
in CI.

## API versions

- `1.0` is served under `/v1/`. Minor versions only add things.
- Unknown request fields are refused, so a client that sends a newer
  field to an older runtime learns this immediately (`invalid_request`).
- Unknown `/vN/` returns `not_found` with `supported_versions`.

## Clients

| Client | Status | Transport notes |
|---|---|---|
| Rust `syndeo-runtime-client` | implemented; used by all contract tests | rustls + platform verifier (or a given CA); streams on dedicated connections |
| Swift `clients/swift` | implemented; integration-tested on macOS against the runtime with the mock engine. iOS execution, a person-facing viewer and real-browser behaviour unverified | `URLSession`; `bytes(for:)` for SSE on a session of its own with no per-host cap; a given CA as the only anchors, host name checked |
| Java `clients/java` (Java/JVM SDK, Java 17+) | implemented; integration-tested on Linux against the runtime with the mock engine, on Azul Zulu JDK 17 and 21. Its jars are built with the JDK alone, and a separate project uses them in a container with no Python. Candidate jars only: nothing published. Not an Android, Kotlin Multiplatform or mobile SDK; no viewer; real-browser behaviour unverified | `java.net.http.HttpClient`, HTTP/1.1; streams on a second `HttpClient`, each read on its own thread; the JDK's CAs or a given CA as the only anchors, host name checked |
| Kotlin | not used: not cleared under the dependency policy; the JVM client is in Java | — |
| Any HTTP client | supported by design | `integration.md` |
