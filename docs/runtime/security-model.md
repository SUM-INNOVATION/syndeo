# Security and privacy model: the browser runtime

Status words used throughout:
- **planned**: designed, no code.
- **implemented**: code exists and compiles.
- **unit-tested**: tests run in-process.
- **contract-tested**: the runtime binary is run as an external process
  over TLS, with the mock engine.
- **browser-tested**: run against a real browser. *Nothing is
  browser-tested, and nothing can be yet: no browser backend is permitted
  (ADR 0005). The mock's results never count.*
- **production-validated**: nothing.

This covers the server runtime (`syndeo-runtime`). The macOS app's model is
`SECURITY.md` at the repository root, and nothing here changes it.

## Mechanisms and established properties

A mechanism being implemented is not the same as a deployment having the
property it aims at. As of this branch:

| Property | Mechanism | Established? |
|---|---|---|
| Callers see only their tenant's sessions, within their scopes | bearer credentials, tenant from the credential, scopes, session restriction | contract-tested on the mock |
| Exclusive control, fencing, private mode | the control state machine, epochs, the revocation barrier | contract-tested on the mock; **not in a browser** |
| Sessions survive storage faults without acting blind | admissions written before dispatch, unrecorded results reported as unknown (ADR 0003, "When state cannot be recorded") | contract-tested with injected write, flush, rename and directory-flush faults; not tested against real disk failure or power loss |
| Web content is sandboxed, and sessions are isolated from each other | the engine's sandbox, verified from `/proc`; a process group and profile per session (ADR 0004) | **not established**: no engine has run. The verification code exists and has never checked a real engine |
| Pages reach only allowed, public destinations | the per-session egress proxy; with `--network-isolation namespace`, a network namespace per session whose only way out is that proxy | proxy unit-tested with real sockets; the namespace tested on Linux CI with a probe process; **not established** with a real engine (R-03) |
| Profiles and session state are encrypted at rest | none in the runtime: they are plain files in owner-only (0700/0600) directories | **not established**. At-rest encryption is the host's (volume or full-disk encryption), and the runtime does not check for it |
| Data stays in the deployment's region | the runtime's own code opens no outbound connection except the egress proxy carrying a session's page traffic; names are resolved by the host's resolver | **not demonstrated**: a code property, with no capture of a deployed host's traffic. Region placement is the operator's |
| No vendor telemetry or vendor calls | none in the runtime's code; the engine must make none (ADR 0004) | **not demonstrated**: no engine has run, and no egress capture exists |
| Dependencies meet the project's dependency policy | `docs/dependency-policy.md` and its audit | **not met** for the whole workspace; see the policy's open items |

## Assets

| Asset | Where it lives | Who may see it |
|---|---|---|
| Page content, form values, screenshots, frames | browser memory; frames briefly in runtime memory | the session's tenant: the application, and the agent or human it authorizes, subject to control state and private mode |
| Private input (typed during private mode) | browser memory and the website | the human who typed it, and the website |
| Cookies, storage, cache | the session's profile directory | that session's browser only |
| Application credentials | operator's apps file: SHA-256 hashes, 0600 | the operator |
| Actor tokens | runtime memory: hashes | the issuing application, and the holder |
| Audit log | `state/audit.jsonl`, 0600 | the operator |
| The engine's control channel | a private pipe to, or the address space of, the runtime | the runtime only |

## Trust boundaries and actors

1. **The public network to the API listener.**
   - TLS is mandatory off loopback.
   - Every call needs a bearer credential.
   - The tenant is derived from the credential, never from input.
2. **Application to actor.** Applications mint narrower, shorter-lived
   tokens. An actor never exceeds its application's scopes or sessions.
3. **Agent and human, within one session.** Exclusive control is fenced by
   epoch (ADR 0003). Private mode withholds observation from the agent and
   the application.
4. **Runtime to engine.** A sandboxed engine, one process group per
   session. Its control channel is private, never a port (ADR 0004).
5. **Browser to network.** A per-session egress proxy with origin and
   address policy (ADR 0004).
6. **Session to session, and tenant to tenant.** These are separate process
   trees, profiles, proxies and policies. Tenant identity is checked on
   every lookup: another tenant's session ID returns `not_found`, not
   `forbidden`, so existence doesn't leak.
7. **Operator to runtime host.** The operator is trusted. Root on the host
   sees everything. That is out of scope for this model, and stated as
   such.

## Threats and controls

| # | Threat | Control | Status |
|---|---|---|---|
| T1 | Unauthenticated caller reaches sessions | bearer auth on every route except `/v1/health` | contract-tested |
| T2 | A tenant names another tenant's session | lookups filter by the credential's tenant | contract-tested (`sessions_are_invisible_across_tenants`) |
| T3 | Agent token escalates scope or reach | subset-of-application scopes, session restriction, TTL ≤ 12 h, revocation checked at each dispatch step | contract-tested (`cancellation_and_revocation_stop_the_agent`) |
| T4 | Agent acts after a takeover, pause or crash | epoch fencing at each dispatch step; observation tickets | unit + contract-tested |
| T5 | Agent sees private input | private mode revokes agent and application observation; revocation barrier on the stream gate; password fields redacted even to the human's API reads; audit holds lengths only | contract-tested with synthetic secret; browser requirement written, blocked |
| T6 | Replay or duplicate of a consequential request | idempotency keys bound to credential, session and body digest; `outcome_unknown` after a crash, never re-run | contract-tested |
| T7 | Page reaches internal networks or cloud metadata | egress proxy: resolve, check every address, connect to the checked address. The engine must send loopback through the proxy and use no transport that bypasses it (ADR 0004) | proxy unit-tested on sockets; engine side blocked |
| T8 | Page leaves the allowed origins | API check on `navigate` and proxy enforcement on everything else; refused HTTP gets no response, so no content can be injected under the refused origin | unit-tested; browser requirement written, blocked |
| T9 | Web-content compromise escapes to host or other sessions | the engine's sandbox required and verified from `/proc`: seccomp-BPF on and a separate PID namespace for every web-content process, else the session fails; weakening settings refused; separate process groups | check unit-tested (`procs.rs`); engine blocked |
| T10 | Tenant reaches the engine's control channel | private pipe or in-process only, never a port; engine commands are not exposed through the API | requirement (ADR 0004); engine blocked |
| T11 | An engine process bypasses the proxy | with `--network-isolation namespace` (Linux): the session's processes have only a loopback device, whose only listener is the session's proxy. Off by default while only the mock exists | implemented; tested on Linux CI with a probe process inside a session's namespace (its proxy reachable; another session's proxy, the host's loopback and a network address not). **Not yet with an engine**, whose processes must be started inside (R-03) |
| T11a | One session's browser uses another session's egress proxy | with `--network-isolation namespace`, each proxy listens inside its own session's namespace, out of reach of other sessions and of the host. With `none`, each proxy accepts any loopback connection | namespace: tested on Linux CI; `none`: **gap** |
| T12 | Website content poisons the agent (prompt injection) | out of the runtime's power to prevent. The runtime limits blast radius: origin policy, no downloads by default, upload only through `upload_file` with a size cap, every action audited, and the human can take over | partial, by design |
| T13 | Resource exhaustion by a tenant | the runtime's session limit (16 by default) and each tenant's quota (an operator-set quota, or else the limit shared evenly among the tenants in the applications file), checked and reserved atomically so racing creations cannot pass either; open connections capped (half the open-file limit, which is raised to the hard limit at start), the excess closed before TLS; a request head must arrive within 30 s, including on an idle connection; a request body must start within 20 s and keep up 500 bytes a second (mod_reqtimeout's defaults), or it is answered 408 `request_timeout`, nothing is executed and the connection closes; per credential, requests in flight (twice the session limit) and a token-bucket rate (50 a second, bursts of 100), refused with 429 `rate_limited` and `Retry-After`; each session's egress proxy holds at most a share of the descriptors (an eighth of the open-file limit among the sessions, at most 256 connections), the excess closed and recorded as a refusal; a failed accept pauses a second instead of spinning; streams per session capped at 8, unopened tickets expire after 30 s, each ticket opens once; request body cap 16 MiB; upload cap 10 MiB; frames latest-wins | contract-tested: session limit under racing creations, tenant quotas (default share and an operator's, which wins), connection cap, header timeout, a stalled body cut off and a slow one above the rate read whole, in-flight and rate limits per credential with another credential unaffected; unit-tested: the egress cap, the token bucket, raising the open-file limit. The per-credential numbers and the egress cap are **provisional**: no engine runs, so no agent's request pattern or page's connection count has been measured. **Not yet:** an application-wide aggregate across the actor tokens it mints, and per-destination limits in the egress proxy |
| T14 | Crash loops | ≤ 3 restarts in 300 s, then `failed`; restarted sessions are paused | implemented; browser requirement written, blocked |
| T15 | Stale state after restart is trusted | restart → lifecycle `closed`, control `paused` with a new epoch, actor tokens gone, in-flight idempotency entries `outcome_unknown` | contract-tested |
| T16 | Secrets in logs or reports | the audit records element refs, origins and lengths, never values or URLs with paths; tracing logs no request bodies | contract-tested: audit contains neither the synthetic secret nor typed text |
| T17 | Supply-chain compromise of the engine | engine choice open (ADR 0005); it must come from a source with security support, pinned and verified, and pass the dependency policy | open |
| T18 | Vendor telemetry or cross-region calls | the runtime's code makes no outbound calls of its own; the engine must contact no vendor service on its own (ADR 0004) | runtime: implemented, not demonstrated; engine: none; an egress capture is planned |
| T19 | CAPTCHA, passkey, or site restriction circumvention | not done, by policy. A passkey on the person's device cannot be used by a server-side browser; the runtime offers human takeover instead | policy |

## Private mode

Private mode is enforced by the runtime; it does not rely on the model.

1. **Entry.** `enter_private_mode`, or taking control with
   `private: true`, is a control transition:
   - the epoch moves;
   - the session's `gate` is taken for writing;
   - every agent and application stream is revoked and ended with a
     `revoked` event;
   - the gate is released only after every stream task has left its send
     path.

   The person's call returns after this barrier. Every other observation
   path (`observe_page`, `inspect_*`, `read_field`, `capture_view`,
   `get_page_state`, `get_visible_text`, `start_stream`) checks
   `check_observe`, which refuses the agent and the application with
   `observation_revoked`. An observation already in progress when the
   transition happened is discarded by its ticket.
2. **During.** The human's own API reads redact password-type fields to
   `Redacted{length}`. Typed text is never audited, only its length.
3. **Exit.** `exit_private_mode` leaves observation **revoked**. Only
   `allow_agent_observation`, or an explicit offer of control to the agent,
   restores it. The person decides whether what happened is shown.
4. **What it doesn't cover.**
   - The website receives what the person typed, which is the point.
   - The page's state after exit can reflect private input, for example a
     "welcome, Ada" page. That is why observation stays revoked until the
     person allows it.
   - The page can still be seen through the person's own stream, so
     recording that stream is the person's choice.

Adversarial verification: `the_demonstration_flow_holds_its_rules` (mock)
and `the_continuous_demonstration` (real browser, blocked) type the synthetic secret
`SYNTH-SECRET-7f3a9c`, and then assert three things:
- every agent and application observation path is refused;
- the audit log does not contain the secret;
- the agent's later reads see only `Redacted{length}`.

## Persistence, suspension and deletion

| Data | Ephemeral session | Persistent session | Deleted session |
|---|---|---|---|
| `session.json` (policy, control state, lifecycle; no page content) | kept until deletion | kept | removed |
| Profile: cookies, storage, cache | removed when the engine stops; never restored | kept across suspend, hibernate, restart | removed |
| Idempotency records (results, no page content beyond the API responses) | in `session.json`; dropped 24 h after completion, at the session's next keyed request | same | removed |
| Audit lines | kept `audit_retained_days` (30) | same | **kept** for the retention period (they name the session, operation, origin and lengths, not content) |
| Actor tokens | memory only, ≤ 12 h | memory only, ≤ 12 h | not revoked; a token restricted to the deleted session reaches nothing, and every token expires within 12 h |

- `delete_session` stops the engine's process group, records the deletion
  durably, removes the session directory, flushes its parent, and returns a
  `DeletionReport` saying what was removed. If the runtime dies part-way,
  the next start finishes the deletion; a deleted session never comes back
  (contract-tested: `interrupted_deletions_and_creations_are_finished_at_start`).
- State files (`session.json`, the apps file, the pruned audit log) are
  replaced atomically and durably: a fresh 0600 temporary file, flushed,
  renamed into place, then the directory flushed.
- Audit expiry is enforced by `syndeo-runtime` at startup and hourly
  (`Audit::prune`, unit-tested). A line whose time can't be read is kept,
  not dropped. **Planned:** an operator command.
- Freeze (`SIGSTOP` of the group) keeps memory. Hibernate stops the
  engine and keeps the profile, and is persistent-only.
- When an application calls `resume_session` (after hibernation) or
  `restore_session`, the engine reopens the last committed http(s) URL
  with a plain GET, after checking it against the session's policy. Form
  posts are never replayed. After a **crash**, nothing is reopened: the
  page is `about:blank` until someone acts.
- Engines must be stopped gracefully first, so they write cookies and
  storage to the profile, and only then is the process group killed. Each
  backend states how (requirement; no backend yet).

## Supply chain

- Rust dependencies come from crates.io only. `cargo-deny` enforces the
  license allowlist and bans OpenSSL and native-tls.
- On 2026-12-13, two parts of the workspace lockfile had advisories:
  - The workspace was already carrying advisories on `main` (v0.3.0). The
    runtime branch updates serde, serde_json, url and pin-project-lite to
    patch releases that fix them.
  - The advisories through `syndeo-net`'s QUIC and Noise stack (quinn,
    snow, curve25519-dalek), `syndeo-webkit` (cookie) and `syndeo-agent`
    (wasmtime) remain in the desktop and CLI binaries. The runtime no
    longer links any of them: it uses `syndeo-reach` instead of
    `syndeo-net`. See `licensing.md` and #87.
- The engine: none permitted yet (ADR 0005). Whichever is chosen, images
  must be rebuilt on each of its security releases, an operational duty
  (`deployment.md`).

## Known gaps (also in `risks.md`)

- No per-session network namespace (T11).
- No OIDC or mTLS. No per-credential rate limits.
- Nothing has run against a real browser yet.
- Safe Browsing is off, to avoid vendor calls. Sessions are restricted to
  allowed origins instead.
