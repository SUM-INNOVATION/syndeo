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
| 5 Integration | Rust client; Swift and Kotlin clients; mock provider for integrators; an independent workflow demonstration | Rust implemented and used by every test; `--engine mock` available; Swift/Kotlin **planned** | a customer-style workflow run end to end against a real browser |
| 6 Hardening | network namespace per session; OIDC or mTLS; rate limits; container image; third-party notices; scheduler and shared storage | planned | risk register items R-03, R-07, R-09, R-12 closed |

## The next steps, in order

1. **The owner decides** the engine and the dependency-policy questions
   (ADR 0005, R-01, R-02, R-19).
2. **If option 1 is chosen (WPE WebKit):**
   - Build it from source with WebGL, JPEG XL and AVIF off, in CI or on
     authorized disposable Linux infrastructure.
   - Write the per-session engine host and the WPE backend behind
     `Engine`.
   - Make the first run of `tests/browser.rs`.
3. **Read the measurements.** Record them in `benchmarks/`, and size the
   session cap and host shape from them (R-05).
4. **Work that needs no engine continues meanwhile:**
   - Swift and Kotlin clients;
   - OIDC;
   - network namespace per session (R-03).

## Estimates

These assume one engineer. They are not measured, and none starts before
the owner's decision.

| Work | Estimate | Confidence |
|---|---|---|
| WPE WebKit built from source with the reduced options, pinned, in CI | 1–2 weeks, most of it build plumbing and build time | medium |
| Per-session engine host and the WPE backend (navigation, isolated-world reads, injected input, live frames, snapshots, crash and process-group handling) | 3–6 weeks | low: no part has met the engine yet |
| Confining the engine host from outside, since WebKit leaves its network process unsandboxed (namespaces, Landlock, seccomp around the host) | 1–2 weeks | low |
| Accessibility tree through AT-SPI with no display | 1–2 weeks | low |
| First green run of the blocked requirements, after the backend exists | 1–2 weeks of fixes | low |
| Servo to production standard (option 3) | multiple quarters | very low: web-compatibility work can't be bounded in advance |
| Network namespace per session (needs privileges or a container runtime) | 1–2 weeks | medium |
| Swift and Kotlin clients (HTTP, JSON and SSE), tested against `--engine mock` | 1–2 weeks each | medium |
| OIDC resource-server validation | 1 week | medium |
| Container image that keeps the sandbox on, and a CI test in it | 1–2 weeks (WebKit's sandbox needs user namespaces inside the container) | low |
