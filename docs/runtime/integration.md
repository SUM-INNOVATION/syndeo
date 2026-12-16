# Integrating with the browser runtime

The API is HTTP/1.1 and JSON over TLS, plus Server-Sent Events for live
views. The full operation and error tables are `api.md`, generated from the
code.

Client status:
- **Rust** (`syndeo-runtime-client`): implemented, and used by every
  contract test.
- **Swift** (`clients/swift`, macOS 13+ and iOS 16+): implemented, and
  integration-tested on macOS against the runtime binary serving the mock
  engine (`tests/swift_client.rs`). iOS execution, a person-facing viewer
  and real-browser behaviour are unverified.
- **Java** (`clients/java`, a Java/JVM SDK for Java 17+): implemented, and
  integration-tested on Linux against the runtime binary serving the mock
  engine, on Azul Zulu JDK 17 and 21 (`tests/java_client.rs`).
  - Its jars are built with the JDK alone (`BuildSdk.java`).
  - A separate project uses them against the runtime, in a container with
    a JDK and no Python (`tests/java_sdk.rs`).
  - CI keeps the jars as a candidate for review. Nothing is published.
  - It is not an Android, Kotlin Multiplatform or mobile SDK, and has not
    been built or run for any of them.
  - No viewer yet; real-browser behaviour is unverified.
- **Kotlin**: not used. Its governance (the Kotlin Foundation, of which
  Google is a founding member) is not cleared under the dependency policy,
  so the JVM client is written in Java (decided 2026-12-15).

None of the clients needs Python, a local server or a browser on the client
device. The browser runtime runs separately, on a server, and clients reach
it over HTTPS.

This page is the specification the clients implement. It contains no
unverified client code.

## The shape of an integration

```text
operator:     provision-app  →  application token (sya_…)
application:  create_session{policy}  →  session
              issue_actor_token{agent, scopes, sessions, ttl}  →  syg_…
              issue_actor_token{human, …}  →  syh_…
              transfer_control{assign: agent}  →  epoch E
agent:        navigate/type/click/read_field … with epoch E
human:        start_stream → events (frames, control, revoked, ended)
              request_control{take, private?}  →  epoch E+1 (agent now fenced)
              …types privately…
              exit_private_mode; transfer_control{offer: agent}
agent:        get_page_state, read_field … (verify)
              transfer_control{accept: epoch it verified}  →  continue
application:  complete_session / delete_session
```

## Rules every client must follow

1. **The tenant comes from the credential.** There is no tenant field to
   set, and none is trusted.
2. **Send the epoch you last saw** with every input operation. On
   `stale_epoch`, re-read the page (`get_page_state`) before deciding
   anything. Control changed under you.
   - Every response carries `Syndeo-Control-Epoch`.
   - Every stream emits `control` events.
3. **Idempotency keys.** Operations marked *required* in `api.md` must carry
   an `Idempotency-Key` header (8–128 chars of `[A-Za-z0-9._:-]`).
   - Retry with the **same key and same body**. You get the stored result,
     and nothing runs twice.
   - `idempotency_key_reused` means the body differs.
   - `operation_in_progress` means the first is still running: try again
     later, with the same key.
   - `outcome_unknown` means the runtime restarted mid-operation. Look at
     the page before acting again.
   - The Rust client generates keys for you.
   - **Cancelling is not undoing.** A client that cancels a call, times out
     or closes its connection only stops waiting. Nothing tells the runtime
     to stop, and nothing is reversed. The request may not have arrived,
     may still be running, or may have finished. Find out by retrying
     under these rules, or by reading state, never by sending it again with
     a new key.
4. **Retry by the error's `retry` field**, never by status code alone:

   | `retry` | Meaning |
   |---|---|
   | `safe` | retry the same request |
   | `after_change` | retry only after the condition changes, for example after re-reading the page |
   | `reconcile` | the outcome is unknown, so inspect state |
   | `never` | the request is wrong |
5. **Event streams get their own connection.** A stream's response never
   ends, so the connection it uses is busy for the stream's lifetime.
   - If your HTTP library pools keep-alive connections and lets a stream
     share the request pool, a later request can be queued behind the
     stream forever.
   - We hit exactly this in the Rust client (hyper's pool): about 2 % of
     runs stalled. The fix was a separate client with no idle pooling,
     used only for streams. After it, 0 stalls in 400 runs
     (`engineering-log.md`).
   - **Swift:** use a dedicated `URLSession` for `bytes(for:)` streams,
     and raise its `httpMaximumConnectionsPerHost`. The runtime speaks
     HTTP/1.1, so each stream holds a connection, and URLSession's usual
     cap of 6 a host holds a seventh stream back until another ends.
     `clients/swift` does both, and its tests open 8 streams with
     requests running alongside.
   - **Java (`java.net.http`):** give streams an `HttpClient` of their
     own, so a request never waits for a connection a stream holds, and
     read each stream's body on its own thread. `clients/java` does both,
     and its tests open 8 streams with 20 requests running alongside.
   - **OkHttp:** use a separate `OkHttpClient` with its own
     `ConnectionPool` for EventSource streams.
6. **One stream ticket opens one connection,** within 30 s of
   `start_stream`. At most 8 streams per session.
7. **Treat `observation_revoked` as a normal state,** not an error to retry
   blindly. It means a person is acting privately, or hasn't yet let the
   agent see. Wait for a `control` event (on any stream you still hold) or
   poll `get_session_status`. Don't retry `observe_page` in a loop.
8. **Never put secrets in agent-visible text.** Private mode exists so the
   person, not the agent, enters them.

## The mock engine for integration tests

`syndeo-runtime serve --engine mock …` runs the same API, control, privacy,
idempotency and persistence rules with a deterministic fake page:
- a `/form` with fields;
- a `/done` page;
- frames that are synthetic test cards: PNG, labelled `SYNTHETIC FRAME -
  NO BROWSER`, showing the last pointer position received (`viewer.md`).

It declares fewer capabilities, and the missing ones return
`unsupported_capability`. Its responses say `engine.name == "mock"` and
`sandboxed == false`, so mock evidence can't be mistaken for browser
evidence. Use it in your CI. Nothing it does is a browser test; those need
a real engine, and none is permitted yet (ADR 0005).

## Prompt injection

Websites can contain text written to manipulate an agent. The runtime can't
tell intent. It limits what a misled agent can do:
- the origin policy;
- no downloads unless enabled;
- uploads capped;
- every action audited;
- a person can take over at any time.

Design the agent to treat page text as data.
