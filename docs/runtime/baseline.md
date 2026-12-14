# Phase 0: the baseline, and the twelve questions

> Recorded on 2026-12-13, before the same day's architecture constraint
> removed Chromium. Its remarks on Chromium are historical; the engine
> question is reopened in `adr/0005-linux-engine-reassessment.md`.

Recorded 2026-12-13. Every claim cites source at commit
`83e18147a141e7b8741867fa0da5352f32cf6bfe` (`release: 0.3.0`, tag `v0.3.0`),
or names the command that produced it. "Inference" marks a reading of the
code that was not executed.

## Starting state

| What | Value | How it was read |
|---|---|---|
| Local checkout | `~/Documents/.../syndeo`, branch `main` at `aec2bdc`, clean, 1 behind `origin/main`, no stash | `git status --short --branch`, `git stash list` |
| `origin/main` | `83e18147a141…` = tag `v0.3.0` (annotated `13846ab1…`) | `git fetch`, `git ls-remote` |
| Production release | v0.3.0, published 2026-11-13T05:28:33Z, Latest | `gh release list` |
| Development baseline | `origin/main` = the release commit; no unreleased commits | `git log aec2bdc..origin/main` |
| Open PRs | #55 (draft, passkey signing, do not merge) | `gh pr list` |
| Open issues | #17 Windows/ChromeOS, #18 benchmark Chrome, #41 WebRTC, #49 passkeys, #66 manual check | `gh issue list` |
| Existing worktrees | 10, all clean, under `/Users/Shared/syndeo-worktrees` | `git worktree list`, `git status --porcelain` per worktree |
| This work | branch `runtime/phase0` from `83e1814`, worktree `/Users/Shared/syndeo-worktrees/runtime`; nothing committed or pushed | `git worktree add` |

**Release artifacts, verified** (downloaded to a scratch directory; `shasum -a 256 -c SHA256SUMS` → OK for all three tarballs):

| Asset | Contents | Architecture (`file`) |
|---|---|---|
| `syndeo-0.3.0-x86_64-unknown-linux-gnu.tar.gz` | `syndeo syndeo-net syndeo-keystore syndeo-agent syndeo-proxy syndeo-ui`, README, LICENSE, `tools/wordcount.wat` | ELF x86-64, glibc |
| `syndeo-0.3.0-aarch64-unknown-linux-gnu.tar.gz` | the same six | ELF aarch64, glibc |
| `syndeo-0.3.0-aarch64-apple-darwin.tar.gz` | the six plus `syndeo-webkit` | Mach-O arm64 |
| `Syndeo-0.3.0.pkg` | `/Applications/Syndeo.app` only (`ci/macos-app/bundle.manifest`) | arm64 |

No Linux artifact contains a browser engine. The Linux `syndeo-ui` links only
`libc.so.6 libgcc_s.so.1 libm.so.6` (strings of the binary; windowing is loaded
dynamically by winit). `syndeo-servo` has not shipped since v0.1.3
(`crates/syndeo-servo/src/cli.rs:29`).

**Infrastructure available to this work**

| Resource | State | Usable for browser execution? |
|---|---|---|
| This Mac (Apple M5, 10 cores, 16 GiB, macOS 26.6) | Rust 1.98.1; targets incl. `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-musl`; `limactl`/`qemu` installed, **no VM exists**; no Docker | **No** — the directive forbids installing engines/VMs here |
| `goat_short` | macOS arm64 relay host (memory note) | No (not Linux, not authorized for this) |
| GitHub Actions, hosted runners | enabled; `ubuntu-22.04`, `ubuntu-22.04-arm` already used by release.yml; 0 self-hosted runners | **Yes, once a branch may be pushed** — CI has no input that takes an arbitrary ref (`ci.yml` `workflow_dispatch` has no inputs) |
| GitHub token | scopes `repo, workflow, read:org, gist`; admin on the repo | Issues may be created (authorized); pushes are not authorized by this directive |

**Environment blocker:** no real Linux browser can run until either a task
branch may be pushed (to run hosted-runner jobs) or another Linux host is
authorized. Tracked in the engineering log and the acceptance ledger.

## The twelve questions

### 1. Which components are platform-independent?

| Component | Evidence |
|---|---|
| `syndeo-dom` (html5ever parser, no JS) | no cfg gates; "Nothing here fetches" `syndeo-dom/src/lib.rs:9` |
| `syndeo-cache` | only `F_BARRIERFSYNC` is macOS-gated (`syndeo-cache/src/blob.rs:402-415`) |
| `syndeo-peer` | no cfg gates |
| `syndeo-net` library (DNS, pooling, H1/H2/H3, WebSocket, `reach::is_public`) | portable; the binary is unix-only (`tokio::signal::unix`, `syndeo-net/src/main.rs:154`) |
| `syndeo-ipc` | unix sockets, length-prefixed JSON (`syndeo-ipc/src/frame.rs:1-4`); unix-only |
| `syndeo-proxy` | builds on Linux; `ca --trust` is macOS-only (`syndeo-proxy/src/keychain.rs:72-84`) |
| `syndeo-shell`, `syndeo-agent` | build on Linux (`/proc/self/exe`, `renameat2`, Landlock) |
| In `syndeo-app`: `agent.rs` (control protocol + MCP server), `tabs.rs`, `downloads.rs`, `address.rs`, `spaces.rs`, `favorites.rs`, `sidebar_model.rs` | plain Rust, compiled everywhere with `allow(dead_code)` off macOS (`syndeo-app/src/main.rs:14-55`); `agent_client.rs` is `cfg(unix)` |

CI compiles and tests all 13 members on `ubuntu-22.04` (`ci.yml` job `test`).

### 2. Which depend on macOS APIs or frameworks?

- `syndeo-webkit`: every dependency except `anyhow` is under
  `cfg(target_os = "macos")` (`syndeo-webkit/Cargo.toml:17`); the binary is a
  stub elsewhere (`src/main.rs:15-34`). Uses WebKit, Network.framework
  (`proxied_macos.rs:83`), Security/CoreFoundation (`pin_macos.rs:29-30`).
- `syndeo-app`: `app_macos, browser_macos, chrome_macos, command_bar_macos,
  control_macos, downloads_macos, peer_macos, settings_macos, sidebar_macos,
  spaces_macos, tabs_macos` (gated in `main.rs:14-55`).
- The control server's identity and approval: `getpeereid` + `LOCAL_PEERPID`
  (`peer_macos.rs:55-82`), `proc_pidinfo` parent walk (`:85-135`), `SecCode*`
  signature reading (`:154-247`), modal `NSAlert` (`control_macos.rs:1000-1064`).
- `syndeo-keystore`: Secure Enclave path (`lib.rs:27-28`); on Linux it needs a
  D-Bus Secret Service instead (see Q4).
- `syndeo-agent`'s macOS sandbox is Seatbelt (`sandbox.rs:102-181`).

### 3. Can any existing embedded engine actually run on Linux?

**No engine in the repository renders web content on Linux today.**
- WKWebView is macOS-only by construction (`syndeo-webkit/src/main.rs:7-13`).
  There is no WebKitGTK or WPE code anywhere.
- Servo 0.5 (`syndeo-servo`) has no OS gate, but CI only `cargo check`s it, on
  macOS, weekly (`ci.yml:813-833`); it needs a winit window and GL
  (`syndeo-servo/src/main.rs:306-320`), and is documented as unsafe for
  untrusted sites (`cli.rs:23-27`, `SECURITY.md:109-121`).
- `syndeo-ui` is "a reader, not a renderer" (`syndeo-ui/src/page.rs:3-6`).
- Executed evidence: none. Running any of these on Linux is blocked (see
  infrastructure).

### 4. Can a browser session start and obtain authorization without a person at the host?

**No, by design.**
- Syndeo.app: every new agent process must pass a modal `NSAlert`
  (`control_macos.rs:1056`), whose default button is Deny
  (`control_macos.rs:1045-1053`); the control socket exists only while the
  `AgentControl` default is on, off by default (`agent.rs:66-68`).
- The shell/keystore path on Linux: the keystore needs D-Bus Secret Service
  (`syndeo-keystore/src/wrapping.rs:1-16`), interactive `init`
  (`signing.rs:91-92`), and a mandatory passphrase on Linux
  (`presence.rs:74-80`); prompts without a TTY decline everything
  (`syndeo-shell/src/prompt.rs:533-555`).
- Unattended server operation therefore needs a **new**, deliberately
  provisioned authorization path (ADR 0002). Desktop consent is not touched.

### 5. Can Syndeo operate without a desktop environment?

Partly. `syndeo browse`, `stats`, `peer serve` need no display and no keystore
(`syndeo-shell/src/main.rs`; README "Everything that is not the keystore runs
headless", `README.md:923`). Nothing that renders does: Syndeo.app and
`syndeo-webkit` need AppKit; `syndeo-ui` and `syndeo-servo` need X11/Wayland
and a GPU (`README.md:914-915`).

### 6. What survives browser/runtime restarts today?

| State | Survives? | Evidence |
|---|---|---|
| Tabs (http/https only), spaces, folders | yes, `~/Library/Application Support/Syndeo/session.txt`, 0600 | `tabs.rs:262-296`, `tabs_macos.rs:474-494` |
| Cookies, storage, WebKit cache | yes, `WKWebsiteDataStore.defaultDataStore` | `proxied_macos.rs:128-130` |
| Favorites, spaces list, search engine, `AgentControl` | yes, NSUserDefaults | `sidebar_macos.rs:294-323`, `settings_macos.rs:41` |
| Agent grants | **no**, in-memory only | `control_macos.rs:662-683` |
| Agent tabs | **no**, excluded from the session file | `app_macos.rs:1216-1220` |
| Downloads list, closed tabs, direct-routed hosts | no | `downloads.rs:1`, `app_macos.rs:327,339` |
| Proxy cache | yes, redb + blobs, plaintext | `syndeo-cache/src/cache.rs:144-151` |
| Keystore seed | yes, sealed | `syndeo-keystore/src/custody.rs:27-51` |
| Supervised children after a crash | **not restarted** — no restart policy exists | `syndeo-shell/src/supervisor.rs` (none found) |

### 7. Which interfaces allow external programmatic interaction, and through which transport and trust boundary?

| Interface | Transport | Trust boundary |
|---|---|---|
| `Syndeo control` / `Syndeo mcp` (subcommands of the app executable, `main.rs:9-11`) | JSON lines over unix socket `~/Library/Application Support/Syndeo/agents/control.sock`, dir 0700, socket 0600 (`agent.rs:72-79`, `control_macos.rs:236-277`); MCP JSON-RPC on stdio (`agent_client.rs:280-322`) | same uid (`getpeereid`), parent-chain identity shown in a modal prompt; the code signature is displayed, **not enforced** (`peer_macos.rs:204`); scopes read/navigate/act/script, script separately granted (`agent.rs:84-207`); max 16 connections, 30 req/s (`control_macos.rs:79`, `agent.rs:63-64`) |
| `syndeo-proxy` | HTTP/1.1 forward proxy on loopback (default `127.0.0.1:8899`) | none when started by hand (`README.md:1220-1223`); per-launch Basic credential only with `--auth-stdin` (`syndeo-proxy/src/auth.rs:62-104`); `--listen` does not enforce loopback (`main.rs:416-418`) |
| `syndeo-ipc` sockets (`net`, `keystore`, `shell`) | length-prefixed JSON over unix sockets | file modes (`syndeo-ipc/src/transport.rs`) |

None is a network API; none is multi-tenant.

### 8. Can actual browser content be streamed and remotely controlled?

No. The only capture is a one-shot `takeSnapshotWithConfiguration` PNG for an
approved local agent (`control_macos.rs:1685-1716`). There is no frame stream,
no remote input path, and no human-takeover state (searched; none found). The
person's Stop button revokes the agent and hands its tabs to the person
(`control_macos.rs:1066-1125`).

### 9. What changes are needed for concurrent isolated sessions?

Everything below the UI:
- **Profiles:** every Syndeo.app window, agent windows included, uses the one
  `defaultDataStore` (`proxied_macos.rs:128-130`; `settings_macos.rs:9-11`).
  Agent separation is UI-only (`sidebar_model.rs:74-81`).
- **Cache:** one unpartitioned shared cache per proxy (`syndeo-proxy/src/main.rs:906-912`);
  the request's `Cookie` header is not considered when storing
  (`syndeo-cache/src/policy.rs:208-224`), which is RFC-legal and a cross-user
  leak for a multi-tenant deployment.
- **Network:** no destination policy at all. `reach::is_public`
  (`syndeo-net/src/reach.rs:18-89`) is consulted only for cache admission
  (`fetch.rs:335`); `169.254.169.254` and private ranges are fetched.
- **Processes:** no process groups, no restart policy, no resource limits
  (`syndeo-shell/src/supervisor.rs:197-226`).
- **Identity:** no principal, tenant or session concept anywhere.
Required: one browser process tree + profile per session, per-session egress
policy enforced below the browser, no shared cache by default, and a
container/VM boundary chosen by threat model (ADR 0004).

### 10. Licensing, redistribution and commercial obligations

See `licensing.md`. In short:
- Syndeo declares `MIT OR Apache-2.0` (`Cargo.toml:8`), but `LICENSE` holds MIT
  text only; there is no `LICENSE-APACHE`, no `NOTICE`, and no third-party
  notices in any artifact. Binary redistribution of MIT/BSD/Apache
  dependencies without their notices is a compliance gap today.
- Chromium: BSD-3-Clause for Chromium's own code
  (chromium/src `LICENSE`), plus many third-party licenses; codecs and fonts
  carry their own obligations. Chrome for Testing is "purely for browser
  automation and testing purposes. It should only be used to consume
  trustworthy content" (developer.chrome.com/blog/chrome-for-testing, read
  2026-12-13).
- WebKitGTK/WPE: LGPLv2 + BSD (wpewebkit.org FAQ); LGPL relinking obligations
  apply to distributed binaries.
- Servo/SpiderMonkey: MPL-2.0, file-level copyleft (mozilla.org MPL FAQ).

### 11. Cost of extending existing engines versus adding another

See ADR 0001. Summary: extending WKWebView to Linux is impossible (it does not
exist there). Completing Servo to production safety is a browser-engine
project with no upper bound we can estimate credibly. Adding a Chromium-based
runtime reuses a mature automation protocol and is the lowest-risk path;
WebKitGTK/WPE is the credible alternative with a lighter footprint and weaker
automation and compatibility.

### 12. Retain, extract, refactor, replace

| Component | Decision |
|---|---|
| Syndeo.app, `syndeo-webkit`, desktop control/MCP | **Retain unchanged.** macOS behavior is out of scope for modification. |
| `syndeo-net::reach::is_public` classifier | **Reuse** as the basis of egress policy; it is thorough and tested (`reach.rs:18-89`). |
| `syndeo-cache::redact::Redacted` | **Reuse** for URL redaction in runtime logs/audit. |
| `syndeo-app/src/agent.rs` `Backend` trait + MCP server | **Retain**; a later compatibility adapter can expose a runtime session through the same MCP tool names. |
| `syndeo-proxy` / shared cache | **Do not use for multi-tenant sessions** as-is (no destination policy, shared unpartitioned cache, no per-client auth by default). A per-session egress proxy with policy is new code. |
| `syndeo-shell` supervisor | **Not reused** for browser supervision: no process groups, restarts or limits. The new runtime supervises its own browser trees. |
| `syndeo-agent` (WASM tool runner) | **Separate concept**; not the runtime's "agent" (it is a fixed-verb CLI, `syndeo-agent/src/main.rs:85-113`). |
| `syndeo-servo` | **Exclude** from the server runtime (documented unsafe). |
| `syndeo-ui` | Not a browser; not part of this work. |

## Pre-existing findings recorded during inspection

These are not caused by this work, and none is fixed by it. They are listed
because a multi-tenant runtime must not inherit them.

1. Proxy cache: cookie-bearing responses can be stored in the shared cache
   (`syndeo-cache/src/policy.rs:208-224`). Not reachable cross-user in the
   single-user desktop product.
2. No destination policy in net/proxy (above).
3. `syndeo-proxy run` without `--auth-stdin` is an unauthenticated proxy, and
   `--trace-requests` defaults to on and logs full URLs
   (`syndeo-proxy/src/main.rs:71-80, 922-934`).
4. `release.yml:81` interpolates `${{ inputs.version }}` into a shell script
   (an injection pattern reachable only by people who may dispatch it).
5. A keystore-adjacent Linux sandbox observation was reported privately to the
   owner rather than here, per `SECURITY.md:3-7`.
