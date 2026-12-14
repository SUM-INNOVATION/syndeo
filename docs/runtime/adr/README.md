# Architecture decision register: the browser runtime

| ADR | Decision | Status | Revisit when |
|---|---|---|---|
| [0001](0001-linux-browser-engine.md) | Chromium over CDP | **withdrawn** 2026-12-13 (architecture constraint: no Chromium); superseded by 0005 | — |
| [0002](0002-api-transport-and-authorization.md) | HTTP/1.1 + JSON over TLS, `/v1/`; SSE for live views; operator-provisioned application tokens; app-minted, scoped, short-lived actor tokens; idempotency keys | accepted provisionally | OIDC/mTLS work; if SSE latency is measured insufficient |
| [0003](0003-exclusive-control.md) | One state machine with a monotonic epoch; fencing at every dispatch step; human priority; explicit return at a verified epoch; private mode with a revocation barrier; nothing resumes by itself | accepted provisionally | after browser execution of ledger 07–11 |
| [0004](0004-isolation-and-network-policy.md) | Engine-neutral: process group + profile per session; private control channel; sandbox verified from `/proc`; per-session egress proxy with origin and resolved-address policy; durable state and deletion | accepted provisionally | network namespaces (R-03); when a backend is chosen |
| [0005](0005-linux-engine-reassessment.md) | The Linux engine, reopened: WebKitGTK, WPE WebKit and Servo assessed against the isolation rules and the dependency policy | **open**: no engine permitted | the founder's engine and dependency-policy decisions |

"Accepted provisionally" means implemented, reversible, and not yet proved
against a real browser.
