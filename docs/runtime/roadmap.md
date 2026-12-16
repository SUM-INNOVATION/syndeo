# Roadmap: the browser runtime

Status words are as in `acceptance-ledger.md`. Estimates are assumptions,
not measurements, and are restated when measurements arrive.

**No browser engine is permitted (ADR 0005).** The Chromium backend was
removed on 2026-12-13, before it ever ran. Everything marked
*contract-tested* below ran against the mock engine, which is not a
browser.

| Phase | Scope | Status 2026-12-13 | Exit criterion |
|---|---|---|---|
| 0 Discovery & architecture | baseline, capability matrix, ADRs, threat model, licensing, compatibility, estimates | done for the engine-neutral parts. **The engine is open** (ADR 0005) | the owner's engine and dependency-policy decisions |
| 1 Linux execution | engine interface; egress proxy; sessions API; observation and interaction; field read-back | engine-neutral parts implemented and contract-tested; **no engine backend**; browser requirements written and blocked | ledger 01–05 and 23 browser-executed in CI |
| 2 Remote interaction | live view over SSE; pointer, keyboard, touch and IME input; viewport revision fencing | runtime side implemented and contract-tested | ledger 06 browser-executed; frame rate and latency measured |
| 3 Collaboration | control state machine; epochs; takeover; explicit return; private mode with revocation barrier | implemented; unit- and contract-tested | ledger 07–11 browser-executed |
| 4 Persistence & optimization | persistent profiles; freeze and hibernate; restore after restart; crash restart policy; retention; durable deletion; resource accounting | runtime side implemented and contract-tested, including interrupted deletions; process accounting from `/proc` is engine-neutral | ledger 12–19 browser-executed; bench results in `benchmarks/` |
| 5 Integration | Rust client; Swift and JVM clients; mock provider for integrators; an independent workflow demonstration | Rust implemented and used by every test; `--engine mock` available; Swift integration-tested on macOS and Java (JVM) on Linux with JDK 17 and 21, both against the runtime with the mock engine; Kotlin not used (dependency policy) | a customer-style workflow run end to end against a real browser |
| 6 Hardening | network namespace per session; OIDC or mTLS; rate limits; container image; third-party notices; scheduler and shared storage | planned | risk register items R-03, R-07, R-09, R-12 closed |

## The next steps, in order

1. **The engine stays open, and no assessed engine can fill it.** The owner
   admits no exceptions for Google components, and no major engine fork.
   Under those terms, WPE WebKit, WebKitGTK, Gecko, Ladybird and Servo are
   all excluded (ADR 0005). Each requires excluded components in its core,
   with no build option to remove them. The estimates below cannot start
   until that changes.
2. **Work that needs no engine continues, in this order:**
   - resource, connection and authorization limits: the slow-body time
     limit, per-tenant session quotas, per-credential limits and egress
     connection caps are in, with provisional numbers (security-model T13).
     Still open: an application-wide limit across its actor tokens, and
     per-destination egress limits;
   - the human viewer: authenticated streaming, input, takeover, private
     mode and reconnection, built against an explicitly labelled synthetic
     frame source. Its behaviour is in the Rust client and contract-tested
     (`viewer.md`). That shows the viewer's own behaviour holds, not that
     any browser works with it. A person-facing interface comes with the
     native clients;
   - a network namespace per session (R-03, #85): implemented behind
     `--network-isolation namespace` and tested on Linux CI with a probe
     process. It closes T11a there. An engine must start its processes
     inside it;
   - the Swift client (done: `clients/swift`) and the JVM client, in Java
     (done: `clients/java`). Viewers for both are next. Kotlin is not used:
     it is not cleared under the dependency policy.
3. **Browser requirements stay blocked**, and are not replaced by mock
   tests. The viewer's browser half, compatibility, and anything that needs
   a real browser, wait for an engine.

## Estimates

**No schedule is accepted.** Each estimate assumes one engineer, and starts
only once a permitted engine exists. They are not measured, and will be
restated against measurements.

The engine is assumed to offer all of these:
- a headless mode;
- an automation or embedding interface with script evaluation isolated from
  the page, screenshots and trusted input injection;
- a Linux sandbox that runs in CI.

Where a candidate lacks one, the range below says what it costs.

| Area | Scope | Estimate | Confidence | What moves it |
|---|---|---|---|---|
| First engine launch | obtain or build the engine from a permitted source, pinned and reproducible; start one per session under the runtime, headless, with the sandbox verified from `/proc`; load the synthetic site | 2–5 weeks | low | building from source with options the policy needs (large builds, CI caching); whether the sandbox's prerequisites (user namespaces, seccomp) are available on CI runners and in containers |
| API integration | the `Engine`/`Page` interface on the real engine: navigation, tabs, observation and field read-back in an isolated world, click, type, select, check and upload, fenced between steps; crash detection; stable element references | 3–6 weeks | low to medium | how stable the engine's node identity is; how much of the automation surface is stable and documented |
| Visualization and input | live frames with flow control; pointer, keyboard, touch and IME input with viewport fencing; **a minimal human viewer** (frames, input, control and private-mode states); frame rate and latency measured | 4–8 weeks | low | whether the engine exposes rendered frames (if it offers only screenshots, capture is polled and slower); IME and touch support; the viewer is new work in any case |
| Isolation | a host per session; process-group and sandbox verification on real processes; a network namespace per session routed only through the egress proxy; a container image that keeps the sandbox on | 3–6 weeks | low | unprivileged user namespaces on the target hosts (Ubuntu's AppArmor restriction); how the engine's own processes (for example a network process) can be confined |
| Hardening | crash and restart behaviour on the real engine; resource measurements and limits sized from them; API fuzzing; a security review; a rebuild pipeline for the engine's security releases; soak tests | 4–8 weeks | low | what the measurements show; the engine's security-release cadence |

The areas overlap in part. Added up they are 16–33 weeks, which is not a
schedule. The previous single figure (7–14 weeks) covered fewer areas,
assumed a specific engine that is now excluded, and left out the viewer.

Work that needs no engine:

| Work | Estimate | Confidence |
|---|---|---|
| Swift and JVM clients (HTTP, JSON and SSE), tested against `--engine mock` | done (2026-12-14, 2026-12-15) | — |
| Network namespace per session, mock engine (needs privileges or a container runtime) | 1–2 weeks | medium |
| OIDC resource-server validation | 1 week | medium |
| Per-tenant session quotas, per-credential rate and connection limits | 1 week | medium |
