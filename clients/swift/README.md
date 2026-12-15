# SyndeoRuntime: the Swift client

A client of the Syndeo runtime's API v1, for macOS 13+ and iOS 16+. It uses
Apple's Foundation and Security frameworks only.

Status:
- **Implemented**, and tested on macOS against the runtime binary serving
  the mock engine (`crates/syndeo-runtime/tests/swift_client.rs`, CI
  `runtime-clients`).
- **Not run on iOS.** The package builds for it; nothing has run there.
- **No browser.** The mock's frames are labelled test cards; nothing here
  shows anything about a web page.
- **No viewer yet.** It has streams and input, but not the Rust client's
  `Viewer` (reconnection, input order, takeover; `docs/runtime/viewer.md`).

## What it does

- **Every operation.** `Generated.swift` holds every operation of the
  server's table (method, path, idempotency rule, deadlines) and every error
  code. A test in `syndeo-runtime-core` fails when it differs from the
  server's table.
  - `call(_:ids:body:key:timeoutMs:)` reaches any operation.
  - Typed helpers cover sessions, actor tokens, navigation, observation,
    input, control and streams.
- **Idempotency.** Consequential operations get a fresh `Idempotency-Key`
  unless you pass one. Retry a call that failed in transport with the same
  key and body.
- **Errors keep the runtime's `code`, `retry` and `detail`**, and
  `Retry-After` when sent. Codes this client does not know still decode.
- **The epoch.** Every answer's `Syndeo-Control-Epoch` is in
  `Answer.epoch`.
- **Streams.** Event streams use a `URLSession` of their own, with no
  per-host connection cap. The runtime speaks HTTP/1.1, so each open stream
  holds a connection, and requests never wait behind one
  (`docs/runtime/integration.md`, rule 5).
- **Trust.** `RuntimeClient(base:token:trusting:)` trusts exactly the CA
  certificates given, and checks the host name. Without them, the system's
  trust settings decide.

The live tests in `Tests/SyndeoRuntimeTests/LiveTests.swift` are the worked
examples: each runs against a real runtime in CI.

## Testing

```sh
cargo test -p syndeo-runtime --test swift_client -- --ignored --nocapture
```

This starts the runtime with a test CA's certificate, runs `swift test`
against it, and fails if the live suite was skipped. Plain `swift test` runs
only the unit tests and reports the live suite skipped.

## Why not Linux

Certificate pinning here uses Apple's Security framework. The common
alternative on Linux, swift-nio-ssl, bundles BoringSSL (Google's;
`Sources/CNIOBoringSSL`), which `docs/dependency-policy.md` excludes.
