# The Java client (a JVM SDK)

A client of the Syndeo runtime's API v1 for the JVM, in Java 17. It uses the
JDK's own `java.net.http.HttpClient` and TLS, and one library, Jackson 3,
for JSON.

What this is, and is not:
- **A JVM SDK.** It runs on a JDK 17 or later.
- **Not an Android, Kotlin Multiplatform or native mobile SDK.** It has not
  been built or run for any of them, and nothing here says it would work
  there.
- **No Kotlin.** It is written in Java. It adds no Kotlin compiler, standard
  library, Gradle or Kotlin-based HTTP library (`docs/dependency-policy.md`).
- **No browser.** The tests run against the runtime serving the mock engine,
  whose frames are labelled test cards. Nothing here shows anything about a
  web page.
- **No viewer yet.** It has streams and input, but not the Rust client's
  `Viewer` (reconnection, input order, takeover; `docs/runtime/viewer.md`).

## What it does

- **Every operation.** `Operation.java` and `ErrorCode.java` are generated
  from the server's tables: method, path, idempotency rule, deadlines, and
  what a client may do if no answer arrives. A test in
  `syndeo-runtime-core` fails when they differ from the server's.
  - `call(op, ids, jsonBody, key, timeoutMs)` reaches any operation, and
    `callAsync` returns a future.
  - Typed methods cover sessions, actor tokens, navigation, observation,
    input, control and streams. Models are records and sealed interfaces in
    `Model`; no Jackson type is part of the API.
- **Refused before sending.** An unknown or missing identifier, a deadline
  outside the operation's range, or a malformed idempotency key throws
  `NotSentException`. Nothing reached the network.
- **Idempotency.** A consequential operation gets a fresh `Idempotency-Key`
  unless you pass one. Nothing is retried for you. If no answer arrives,
  `TransportException` says so, gives the key that was sent, and says what
  the operation allows (`ifNoAnswer()`):
  - `SAFE`: call again;
  - `SAME_KEY`: send the same body with the same key, and the runtime gives
    back what it did the first time;
  - `CHECK_STATE`: read the state before deciding.
- **Errors keep the runtime's `code`, `retry` and `detail`**, the HTTP
  status, and `Retry-After` when sent. Codes and values this client does not
  know still decode.
- **The epoch.** Every answer's `Syndeo-Control-Epoch` is in
  `Answer.epoch()`.
- **Deadlines.** `timeoutMs` is sent as `Syndeo-Timeout-Ms`. The client
  waits for that deadline (or the operation's default), plus 10 seconds for
  the answer to arrive.
- **Cancellation.** Interrupting a thread blocked in a call, or cancelling
  a `callAsync` future, abandons the request and closes its connection. The
  call throws `TransportException` with `cancelled()`, and the interrupt is
  kept.
- **Streams.** Event streams use an `HttpClient` of their own, so requests
  never wait behind a stream that holds a connection
  (`docs/runtime/integration.md`, rule 5). `EventStream` reads on its own
  thread and keeps the newest 8 frames if you fall behind. Control,
  revocation and end events are never dropped. Thirty seconds of silence
  fails the stream; the runtime sends a keepalive every 5.
- **Trust.** `RuntimeClient.trusting(base, token, caPem)` trusts exactly
  the CA certificates given. `RuntimeClient.create(base, token)` uses the
  JDK's trusted CAs. Either way the certificate is verified and the host
  name checked, and only `https` is accepted.

The live tests in `src/test/java/.../LiveTest.java` are the worked
examples. Each one runs against a real runtime in CI.

## Building and testing

There is no Maven or Gradle build. Maven's core depends on Google's Guice
and Guava, and Gradle's Kotlin DSL on Kotlin. `build.py` (Python's standard
library only) drives the JDK's tools:

```sh
python3 -I clients/java/build.py fetch             # jars, checked against deps.lock
python3 -I clients/java/build.py jdk 21            # a pinned Azul Zulu JDK (Linux, CI)
JAVA_HOME=... python3 -I clients/java/build.py test   # compile, unit tests
```

The client is compiled with `--release 17`, and any compiler warning is an
error. Every download is checked against its SHA-256 in `deps.lock` before
use.

Against the runtime:

```sh
SYNDEO_TEST_JAVA_HOMES=/path/to/jdk17:/path/to/jdk21 \
  cargo test -p syndeo-runtime --test java_client -- --ignored --nocapture
```

This starts the runtime with a test CA's certificate, and runs the unit
tests and `LiveTest` on each JDK. It fails unless, on every JDK, nothing was
skipped or aborted, and every live test in `LiveTest.java` passed. Without a
runtime, `build.py test --live` fails rather than skipping.
