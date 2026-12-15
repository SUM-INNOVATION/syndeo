# ADR 0004: Session isolation and network policy

- Status: **Accepted provisionally** (2026-12-13); made engine-neutral the
  same day, when the Chromium backend was removed (ADR 0005).
  - **Unit-tested on real sockets:** the egress proxy and its origin and
    address policy.
  - **Unit-tested:** the engine-neutral sandbox report and process-group
    utilities (`procs.rs`).
  - **Contract-tested** with the mock engine: storage, persistence and
    deletion, including deletions cut short by a crash.
  - **Written, blocked:** the real-browser isolation tests
    (`tests/browser.rs`). No browser backend is permitted yet.
- Deciders: implementation engineer; reviewer: the founder's reviewing agent.

## Context

Sessions belong to different tenants. One session must not read another's
cookies, storage, cache, files or processes. Sites must stay within the
session's policy: allowed origins, no private networks, and no cloud
metadata. This must hold whoever is in control, and across transfers. The
channel the runtime drives the engine through must stay internal. The
browser sandbox stays on.

These rules hold for any engine. A backend is acceptable only if it can
meet every one of them; ADR 0005 assesses the candidates against them.

## Decision

### Isolation unit: one engine process group per session

Each session's engine runs:
- with its own profile under `state/sessions/<id>/profile`, directory mode
  0700, and nothing shared between sessions;
- in its own process group, so the whole tree can be signalled, frozen and
  measured as a unit. The runtime records the group in
  `state/sessions/<id>/engine.pgid` while the engine runs;
- with a private control channel (an inherited pipe or the runtime's own
  process), **never** a TCP port or socket another process could reach.
  Tenants see only the Syndeo API (ADR 0002).

Shared-process isolation inside one engine instance (browser contexts,
network sessions sharing one network process) is **not** a tenant boundary.
One crash or compromise of the shared process would affect everyone.

The engine's environment is cleared at launch, with `HOME` set to the
profile, so it can't find the operator's home directory, dotfiles or
keyrings.

### The sandbox is verified, not assumed

Flags or settings that weaken the engine's sandbox, web security,
certificate verification or the proxy are refused, even if an operator
passes them. Each backend lists its own and has a unit test for the list.

After launch, on Linux, the runtime reads `/proc` for every web-content
process in the session's group (the engine says which processes hold web
content). It requires two things of each:
1. `Seccomp: 2` (a seccomp-BPF filter is active);
2. a PID namespace different from the group leader's.

If either is missing, or no content process appears, the session fails to
start (`procs::verify_sandbox`). On platforms other than Linux the check
fails closed.

Deployments must provide what the engine's sandbox needs, without
disabling it. For the candidate engines that is unprivileged user
namespaces, which Ubuntu 23.10 and later restrict through AppArmor (ADR
0005).

### Network: a per-session egress proxy, policy enforced below the page

- Each session gets its own HTTP proxy on `127.0.0.1:0`. It handles
  `CONNECT`, and absolute-form `http://` for plain HTTP. It **never
  terminates TLS**: it sees host names and ports, never content.
- **Name policy.** The proxy checks host and port against the session's
  `allow_origins` and `deny_origins` patterns. Patterns are
  `scheme://host[:port]`, with `*.` allowed for subdomains, and deny
  wins. A refused plain-HTTP request has its connection dropped. A
  refused CONNECT gets 403. Either way the browser shows a network error,
  and no runtime-written page appears under the refused origin.
- **Address policy.** This defends against DNS rebinding and against
  metadata endpoints. The proxy resolves the name itself, checks **every**
  resolved address with `syndeo_reach::is_public` (the reviewed
  classifier), and connects to the address it checked. A private address
  is allowed only if the operator listed that exact socket address in
  `--allow-private`; the test fixtures use this. Cloud metadata
  (`169.254.169.254`), RFC 1918 ranges, loopback, link-local, CGNAT and
  documentation ranges are all refused by default.
- The API checks the policy before `navigate`, for both agent and human.
  The proxy enforces it again for anything the page starts itself: links,
  redirects, subresources, `fetch`.
- The engine must send all of its traffic through the proxy, loopback
  included, and must not use transports that bypass it (QUIC, direct
  WebRTC UDP). It must not contact vendor services on its own: no
  telemetry, update checks, safe-browsing lookups, sync or crash reports.

### Known limit: the proxy is not a network namespace

Web content in a sandboxed process has no direct sockets. The engine's
other processes, though, could open sockets that ignore the proxy setting,
if a bug or an overlooked feature did so. The complete answer is a
per-session network namespace whose only route is the egress proxy.
- It is **implemented** behind `--network-isolation namespace` on Linux
  (#85, `netns.rs`). Each session gets an unprivileged user and network
  namespace whose only device is loopback and whose only listener is the
  session's proxy.
- It is tested on Linux CI with a probe process, **not yet with an
  engine**.
- Production deployments must not expose unprotected private services to
  the runtime host until an engine runs under it (`risks.md` R-03).

### Storage and deletion

- The session directory holds:
  - `session.json`, written atomically and durably: a 0600 temporary file,
    flushed, renamed into place, then the directory flushed;
  - `engine.pgid` while the engine runs;
  - the profile;
  - staged uploads.
- `delete_session` stops the process group, records the deletion durably,
  then removes the directory, flushes its parent, and reports what it
  removed. A runtime that dies part-way finishes the deletion at its next
  start rather than bringing the session back. A directory left by a
  creation that never wrote its state is removed at start.
- Audit lines for the session stay for the configured retention, 30 days by
  default. They contain no page content and no typed text.
- `ephemeral` profiles are removed when the engine stops and are never
  restored. `persistent` profiles survive suspension and restart.

## Rejected alternatives

- **Shared-process isolation in one engine.** The process boundary is
  shared, as explained above.
- **A shared caching proxy** (`syndeo-proxy`). It has one unpartitioned
  cache and no destination policy (`baseline.md` findings).
- **Engine-side host rules as policy.** The engine applies them, so a bug
  in the engine bypasses them. The proxy sits outside the engine.

## Consequences

- Memory per session is a whole engine process group. It is measured in
  `benchmarks/` once a backend exists, not assumed.
- The address check uses the same classifier as the rest of Syndeo.
  Improvements to it apply to both.
