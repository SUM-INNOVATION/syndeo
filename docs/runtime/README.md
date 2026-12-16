# The Syndeo browser runtime

A server for isolated, sandboxed browser sessions behind a versioned HTTP
API. No real browser backend is permitted yet (ADR 0005): today it serves
only a deterministic mock engine, which is not a browser. Its features:
- exclusive control that passes between an agent and a person;
- a live remote view;
- private human input that the agent and the application can't observe;
- durable sessions.

It is new code beside the macOS desktop product, and leaves that product
unchanged.

**Status (2026-12-13):**
- implemented, unit-tested, and contract-tested over TLS with a
  deterministic mock engine;
- browser tests and measurements are written and waiting for the Linux CI
  job (`acceptance-ledger.md`).

| Document | What it holds |
|---|---|
| [baseline.md](baseline.md) | the starting state, the twelve discovery questions, pre-existing findings |
| [capability-matrix.md](capability-matrix.md) | what each engine can do, how, and how far verified |
| [adr/](adr/README.md) | decisions: engine, transport and auth, control, isolation |
| [api.md](api.md) | every operation's rules and the error table (generated from code) |
| [security-model.md](security-model.md) | threat model, private mode, persistence and deletion, supply chain |
| [licensing.md](licensing.md) | dependency licenses and advisories |
| [compatibility.md](compatibility.md) | desktop impact, platforms, versions, clients |
| [acceptance-ledger.md](acceptance-ledger.md) | the 24 acceptance items, each with its test and level |
| [benchmarks/](benchmarks/README.md) | the measurement harness and results |
| [integration.md](integration.md) | how to build a client: rules, retries, streams, the mock |
| [deployment.md](deployment.md) | how to run it (a recipe, not yet executed on Linux) |
| [roadmap.md](roadmap.md) | phases, next steps, estimates |
| [risks.md](risks.md) | the risk register |
| [engineering-log.md](engineering-log.md) | what was done, measured and found, by date |

Code:
- `crates/syndeo-runtime-core` (model, control, idempotency, operation table)
- `crates/syndeo-runtime` (server, engine interface, process utilities, egress, mock)
- `crates/syndeo-runtime-client` (Rust client)
- `clients/swift` (Swift client), `clients/java` (Java client, a Java/JVM SDK built with the JDK alone), `clients/java-consumer` (a project that uses its jars)
- `crates/syndeo-reach` (the shared public-address classifier)
- CI: `.github/workflows/runtime-linux.yml`, `.github/workflows/runtime-clients.yml`, `ci/runtime/`
