# ADR 0002: API transport and authorization

- Status: **Accepted provisionally** (2026-12-13). Implemented and
  integration-tested against the mock engine (`tests/api_mock.rs`). Not yet
  executed with a real browser.
- Deciders: implementation engineer; reviewer: the founder's reviewing agent.

## Context

External applications need a stable interface to create sessions, drive and
observe the browser, watch it live, and hand control between an agent and a
person. The desktop app's interfaces can't serve this
(`baseline.md` Q7). They are same-uid unix sockets with a modal consent
prompt, they have no tenants, and they have no network transport. The
directive also requires the following:
- authorization comes from scoped credentials and policy, not from a
  caller-supplied tenant ID;
- unattended server authorization is deliberate operator provisioning;
- we reuse established mechanisms rather than invent protocols;
- the engine's control channel never reaches tenants.

## Decision

1. **Transport: HTTP/1.1 with JSON, behind TLS.** `hyper` serves it, and
   `rustls` with the `ring` provider terminates TLS (no OpenSSL;
   `deny.toml` bans it).
   - The server refuses to listen on a non-loopback address without TLS
     (`src/main.rs`).
   - Request bodies are capped at 16 MiB.
   - Every request type has `deny_unknown_fields`, so a misspelled field
     is an `invalid_request`, not a silent default.
2. **Versioning.**
   - Paths are prefixed `/v1/`.
   - Every response carries `Syndeo-Api-Version: 1.0`.
   - An unknown version prefix returns `not_found` with
     `supported_versions`.
   - Minor versions only add things: new operations, optional fields or
     error codes. A breaking change gets `/v2/`, served next to `/v1/` for
     a documented overlap.
   - The operation table (`syndeo-runtime-core/src/ops.rs`) is the single
     source. A test checks `api.md` against it, so the document can't drift.
3. **Live view: Server-Sent Events** (WHATWG HTML §9.2, `text/event-stream`).
   - `start_stream` returns a path. `GET` on it streams `StreamMessage`
     events: frames, control changes, revocation and end.
   - SSE is plain HTTP, so it passes the same TLS, authentication and
     proxies as every other call.
   - Frames are latest-wins, so a slow viewer gets fewer frames, never a
     growing queue.
   - Input goes back over ordinary POSTs, which are fenced by the control
     epoch.
   - WebRTC was not chosen. It adds ICE/STUN/TURN, UDP egress and a second
     security surface for a gain in latency that we haven't measured as
     needed. That remains open if measurements show SSE plus JPEG is too
     slow (`roadmap.md`).
4. **Credentials: opaque bearer tokens** (RFC 6750) over TLS.
   - *Application credentials* (`sya_` prefix) are provisioned by an
     operator with `syndeo-runtime provision-app`. The command writes a
     0600 file of SHA-256 token hashes, each with a tenant, an application
     and a scope set, and prints the token once. The tenant comes from
     this record, never from the request.
   - *Actor tokens* (`syg_` agent, `syh_` human) are minted by an
     application through `issue_actor_token`:
     - their scopes are a subset of the application's;
     - they may be restricted to listed sessions;
     - they live at most 12 hours;
     - they are held in memory only, so a runtime restart invalidates
       them, which is intentional;
     - they can be revoked with `revoke_actor`.

     Each token names an actor (`act_…`). That actor's identity is what the
     control state machine holds.
   - Validity is checked again **at each dispatch step**: the fence runs
     before every keystroke of `type`. A revocation therefore stops an
     operation that is already running.
5. **Scopes.** These are the scopes:
   - `runtime:read`
   - `sessions:read`, `sessions:write`
   - `browser:navigate`, `browser:observe`, `browser:interact`
   - `media:view`
   - `control`
   - `actors:write`

   The operation table records each operation's scope, caller kinds,
   authority and idempotency rule.
6. **Idempotency.** Consequential operations require an `Idempotency-Key`
   header, following the IETF httpapi `idempotency-key-header` draft.
   - The key is bound to the credential, the session and a SHA-256 digest
     of the operation and body.
   - Replays return the stored result.
   - A different body under the same key returns
     `idempotency_key_reused`.
   - An operation interrupted by a crash or restart is reported as
     `outcome_unknown`, never re-executed.
7. **Audit.** Each operation appends one JSON line to `audit.jsonl` (mode
   0600). The line records:
   - the time, tenant, application, caller, session and operation;
   - the outcome and the epoch;
   - a redacted target: element reference, origin only, and **text
     length, never text**.

## What this does not do (tracked)

- **No OAuth/OIDC or mTLS yet.** The bearer design leaves room for both: an
  OIDC resource-server validator, or client certificates on the listener,
  can replace the file of hashes behind the same `Principal`.
  Tracked in `risks.md`.
- **No rate limiting per credential yet.** `rate_limited` is reserved
  in the error table, but nothing enforces it yet.
- **Actor tokens don't survive a restart.** This is deliberate: a restart
  resumes nothing (`security-model.md`). The application issues new ones.

## Consequences

- Any HTTP client works. The Rust client (`syndeo-runtime-client`) is a thin
  typed layer, and Swift and Kotlin clients need only HTTP, JSON and an SSE
  reader (`integration.md`).
- The desktop control socket and its consent prompt are unchanged. The
  runtime is a separate binary with a separate trust model.
