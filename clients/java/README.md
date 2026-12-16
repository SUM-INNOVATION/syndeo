# The Java SDK (a JVM SDK) for the Syndeo runtime

A client of the Syndeo runtime's API v1, for the JVM, written in Java 17. It
uses the JDK's own `java.net.http.HttpClient` and TLS, and one library,
Jackson 3, for JSON.

What this is, and is not:
- **A Java/JVM SDK.** It runs on any Java runtime, 17 or later.
- **Java alone on the client device.**
  - Installing, building and running the SDK needs no Python.
  - It needs no local server and no browser installed on the client
    device. The browser runtime runs separately, on a server, and the SDK
    reaches it over HTTPS.
  - The SDK starts no programs: its build fails if any class refers to
    `java.lang.Process`.
- **Not an Android, Kotlin Multiplatform or native mobile SDK.** It has not
  been built or run for any of them, and nothing here says it would work
  there.
- **No Kotlin.** It adds no Kotlin compiler, standard library, Gradle or
  Kotlin-based HTTP library (`docs/dependency-policy.md`).
- **No browser behaviour shown.** It is tested against the runtime serving
  the mock engine, whose frames are labelled test cards. Nothing here shows
  how a real web page behaves.
- **No viewer yet.** It has streams and input, but not the Rust client's
  `Viewer` (reconnection, input order, takeover; `docs/runtime/viewer.md`).

## Using it

Put these on the class path of a Java 17+ program:
- the SDK's jar, `syndeo-runtime-client-<version>.jar`;
- Jackson's `jackson-databind` 3.3.1, `jackson-core` 3.3.1 and
  `jackson-annotations` 2.23.

`DEPENDENCIES.md` gives their Maven coordinates, licenses and SHA-256s. The
SDK's jar bundles no other jar: no Jackson, and no JUnit or other test
library.

`../java-consumer` is a small program of a customer's that uses the SDK
this way. Its README shows the javac and java commands. CI builds and runs
it against the runtime with nothing but a JDK, in a container with no
Python (`crates/syndeo-runtime/tests/java_sdk.rs`).

**Getting the jars.** No release has been published. CI builds candidate
jars for review: the `java-sdk-candidate` artifact of the `runtime-clients`
workflow. It holds:
- the jar, the sources jar and the javadoc jar;
- `SHA256SUMS`, `LICENSE` and `DEPENDENCIES.md`;
- `BUILD-INFO.txt`: the commit, run and JDK it was built from.

Check the jars with `sha256sum -c SHA256SUMS`, or `shasum -a 256 -c
SHA256SUMS` on macOS. You can also build them yourself, as below.

## Building it from source, with the JDK alone

`BuildSdk.java` drives the JDK's own `javac`, `jar` and `javadoc` through
the JDK's source launcher. No Python, Maven, Gradle or Kotlin. Building
needs JDK 19 or later, for `jar --date`; CI uses Azul Zulu 21.0.13.1. The
jars it makes run on Java 17 or later.

```sh
cd clients/java
java BuildSdk.java deps build/sdk-deps                 # Jackson's 3 jars, each checked by SHA-256
java BuildSdk.java jars build/sdk-deps build/sdk        # the jar and the sources jar
java BuildSdk.java javadoc build/sdk-deps build/sdk     # the javadoc jar
```

The `deps` step:
- fetches each jar `deps.lock` pins for the SDK (role `sdk`) from Maven
  Central, with the JDK's HTTP client and its trusted CAs;
- refuses any whose SHA-256 differs from the pin.

If you have the jars already, put them in the directory, and they are
checked rather than fetched.

The `jars` and `javadoc` steps run, in order:
1. **Compile:** `javac --release 17 -encoding UTF-8 -proc:none
   -Xlint:all,-serial -Werror` over `src/main/java`, with the three jars as
   the class path.
2. **Package:** `jar --create --date=<date> --manifest=...`, adding the
   classes, sources or javadoc pages in sorted order, plus
   `META-INF/LICENSE` and `META-INF/DEPENDENCIES.md`.
   - The manifest names the version and the module:
     `Automatic-Module-Name: com.sum.syndeo.runtime`.
   - The version and the date come from `sdk.properties`.
3. **Check the class jar:** only the SDK's package and `META-INF`, and no
   class that starts programs.
4. **Check the javadoc:** it is built with `-notimestamp`. Its pages and
   stylesheets must load nothing from other hosts.
5. **Record the sums:** `SHA256SUMS` for everything in the output directory.

**Reproducibility.** The same source, `sdk.properties` and JDK build give
the same bytes. CI builds the jars twice and compares the sums. Another JDK
build can differ, if only in the `Created-By` line the jar tool writes.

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
  unless you pass one. Nothing is retried for you.
- **Errors keep the runtime's `code`, `retry` and `detail`**, the HTTP
  status, and `Retry-After` when sent. Codes and values this client does not
  know still decode.
- **The epoch.** Every answer's `Syndeo-Control-Epoch` is in
  `Answer.epoch()`. Input carries the epoch you pass, unchanged: after a
  takeover, the runtime refuses it as `stale_epoch`.
- **Deadlines.** `timeoutMs` is sent as `Syndeo-Timeout-Ms`. The client
  waits for that deadline (or the operation's default), plus 10 seconds for
  the answer to arrive.
- **Streams.** Event streams use an `HttpClient` of their own, so requests
  never wait behind a stream that holds a connection
  (`docs/runtime/integration.md`, rule 5).
  - `EventStream` reads on its own thread, and keeps the newest 8 frames
    if you fall behind.
  - Control, revocation and end events are never dropped. A session that
    completes ends its streams with `Ended`, not `Revoked`.
  - Thirty seconds of silence fails the stream; the runtime sends a
    keepalive every 5.
- **Trust.** `RuntimeClient.trusting(base, token, caPem)` trusts exactly
  the CA certificates given. `RuntimeClient.create(base, token)` uses the
  JDK's trusted CAs. Either way the certificate is verified and the host
  name checked, and only `https` is accepted.

## When no answer comes: cancellation, timeouts, lost answers

Interrupting a thread blocked in a call, or cancelling a `callAsync`
future, makes the client stop waiting. It closes that request's
connection, and the call throws `TransportException` with `cancelled()`.
An interrupt stays set for the caller. A deadline that passes throws
`TransportException` with `timedOut()`, and a lost connection throws it
with neither.

**None of these cancels or undoes anything on the runtime.** When no answer
came, the request may:
- never have arrived;
- have arrived and still be running;
- have finished, its answer lost on the way back.

The client cannot tell which. The tests show the client stop waiting and
close its connection (a relay between them sees it hang up). They do not
show that the runtime stopped or reversed anything, and the runtime offers
no way to do so.

What to do next is `TransportException.ifNoAnswer()`, taken from the
operation's table entry:
- **`SAFE`:** call again.
- **`SAME_KEY`:** send the same body again with
  `TransportException.idempotencyKey()`, the key the lost request carried.
  The runtime answers by what happened to the first:
  - it finished: its stored result, with nothing run twice;
  - it is still running: `operation_in_progress`, so try again later;
  - the runtime restarted while it ran: `outcome_unknown`. Observe the
    page before acting, because the website may or may not have seen it.

  Sending a different body with that key is refused
  (`idempotency_key_reused`). Never send it again with a new key: that is a
  second operation. The runtime's guarantee is at most one submission per
  key, not exactly one effect on a website.
- **`CHECK_STATE`:** read the session's state before deciding.

## Dependencies

- **What the SDK needs at run time:** Jackson's three jars, role `sdk` in
  `deps.lock`.
- **What only the tests use:** JUnit 6's console launcher, role `test`. It
  is never packaged with the SDK.
- **What CI uses:** the pinned Azul Zulu JDKs.

Each file is pinned by SHA-256 and checked before use. `DEPENDENCIES.md`
has their licenses. `docs/dependency-policy.md` has their vendors, and the
narrow assessment of JUnit's Kotlin-compiled classes.

## Testing (internal)

The tests are driven by `build.py`, Python's standard library only. It is
CI's orchestration, not part of building or using the SDK:

```sh
python3 -I clients/java/build.py fetch             # jars, checked against deps.lock
python3 -I clients/java/build.py jdk 21            # a pinned Azul Zulu JDK (Linux, CI)
JAVA_HOME=... python3 -I clients/java/build.py test   # compile, unit tests
```

The client and its tests are compiled with `--release 17`, and any compiler
warning in either is an error.

Against the runtime:

```sh
SYNDEO_TEST_JAVA_HOMES=/path/to/jdk17:/path/to/jdk21 \
  cargo test -p syndeo-runtime --test java_client -- --ignored --nocapture
```

This starts the runtime with a test CA's certificate, and runs the unit
tests and `LiveTest` on each JDK. It fails unless, on every JDK:
- `LiveTest.java` declares exactly the live tests the harness requires;
- nothing was skipped or aborted;
- every required live test passed;
- none of JUnit's Kotlin-compiled classes (ten are present in its jar), and
  no class of Kotlin's own, was loaded. JUnit runs with the JVM's
  class-loading log.

Without a runtime, `build.py test --live` fails rather than skipping.

`ci/runtime/java-mutants.py` takes one safeguard out at a time and runs the
suite on JDK 21. Each mutant must be caught by the assertion named for it:
- certificate chain and host name verification;
- the idempotency key after a lost answer;
- epoch fencing;
- private mode's revocation;
- completion reported as ended;
- the harness's requirement that the live tests run.

Each mutant lists every test failure it causes, each pinned to its
assertion. A failure that is not listed, or a listed one missing, means it
was not caught. `ci/runtime/test_java_mutants.py` tests that matcher.
