# Engineering log: the browser runtime

Newest last. Branch `runtime/phase0` from `83e1814` (v0.3.0), worktree
`/Users/Shared/syndeo-worktrees/runtime`. Work happens on the macOS
development host: Apple M5, macOS 26.6, Rust 1.98.1. No browser is
installed or run on it.

The first part of 2026-12-13 below describes a Chromium backend. It was
removed the same day; see "Chromium removed" at the end.

## 2026-12-13

### Baseline and decisions
- `baseline.md` records the starting state, the twelve questions, the
  infrastructure, and pre-existing findings. One finding was reported
  privately, per `SECURITY.md`, and is not described here.
- ADR 0001 chose the engine: Chromium over a CDP pipe, sandbox on and
  verified.

### Built
- **`syndeo-runtime-core`** (no I/O) holds:
  - identifiers, element refs that go stale with their document, epochs;
  - the error table with retry classes;
  - the control state machine;
  - the idempotency store;
  - the operation table, which also generates `api.md`;
  - the request and response models.
  - **31 unit tests pass**, including a 2000-walk random-invariant test of
    the state machine.
  - Three real bugs were found by those tests and fixed:
    1. terminal states left a stale disconnected holder;
    2. the invariant was too strict for a person disconnecting in private
       mode;
    3. the idempotency store couldn't serialize to JSON (non-string map
       keys).
- **`syndeo-runtime`** contains:
  - the CDP pipe client;
  - the Chromium launcher, which refuses weakening flags, verifies the
    sandbox from `/proc` and measures process groups;
  - the per-session egress proxy;
  - auth, audit and the runtime;
  - the HTTP/TLS server;
  - the mock engine.
  - **18 unit tests pass.** The egress tests use real loopback sockets,
    and include a public name resolving to a private address, which is
    refused.
- **`syndeo-runtime-client`** (Rust) is used by every contract test.
- **Contract tests** (`api_mock.rs`) start the runtime binary as a separate
  process over TLS, with two tenants. **9 of 9 pass.** The full suite was
  then run **50 times: 50/50**.
- **Browser tests** (`chromium.rs`, 9 tests) and the **benchmark harness**
  (`bench.rs`) are written and compile. Run without `SYNDEO_CHROMIUM`,
  they **fail**; this was checked. They do not skip.

### Found and fixed while testing
1. **A request could hang behind an event stream** (client side).
   - *Symptom:* the contract suite hung about one run in 50.
   - *Measured:* single-test reproduction gave 4 stalls in about 180
     runs.
   - *Evidence:*
     - At each stall, `lsof` and `netstat` showed only the long-lived SSE
       connections, with ~31 KB unread on each. No connection was
       attempted for the waiting request.
     - The server's audit log showed that request never arrived.
     - With hyper-util pool tracing on, 300 runs showed no stall. The
       race is timing-sensitive.
   - *Fix:* event streams use their own client, which keeps no idle
     connections, so a stream connection can never be handed to a
     request.
   - *Result:* **0 stalls in 400 runs**. If nothing had changed, the
     chance of that would be about 0.01 %.
   - *Consequence:* a rule for every client (`integration.md` rule 5,
     risk R-14).
2. **Stream tickets were unbounded.**
   - Several defects:
     - `start_stream` entries were never removed unless their connection
       ended;
     - a ticket could be opened by several connections;
     - an unopened ticket counted as a live connection, which could hide
       the holder's disconnect;
     - the screencast stopped only on an explicit `stop_stream`.
   - *Fix:*
     - at most 8 streams per session;
     - unopened tickets expire after 30 s;
     - a ticket opens once;
     - only opened streams count toward "connected";
     - the screencast stops when no stream remains, serialized against
       starts.
   - *Test:* `stream_tickets_are_bounded_and_single_use`.
3. **The documentation claimed things the code didn't do.**
   - Neither idempotency expiry (24 h) nor audit retention (30 days) was
     enforced. Both are now implemented: expiry at admission, retention at
     startup and hourly. Retention has a unit test,
     `retention_drops_only_dated_records_past_the_cutoff`.
   - The claim that deletion revokes actor tokens was corrected in the
     document instead. Tokens restricted to a deleted session reach
     nothing, and all tokens expire within 12 h.
4. **A refused plain-HTTP request got a 403 page.** That put runtime-written
   content under the refused origin. Now the connection is dropped and the
   browser shows a network error. CONNECT refusals keep their 403, because
   a 403 to a tunnel request is not rendered as the site.

### Dependencies
- `cargo deny`, run as CI runs it, on the base `83e1814` and on the branch:
  - licenses, bans and sources (`--all-features`): **ok on both**. The
    branch's first attempt failed `bans`: the new crates used unversioned
    path dependencies ("wildcards"). It was fixed the way the existing
    crates do it.
  - advisories: **37 errors on base, 29 on the branch, none new.**
- The 8 fixed findings came from patch updates of crates the runtime parses
  untrusted input with:
  - serde 1.0.230
  - serde_json 1.0.157 (stack-depth bypass)
  - url 2.5.9 (`Url::origin()` stack overflow; the runtime calls it)
  - pin-project-lite 0.2.19
- The runtime used to link all of `syndeo-net`, with libp2p, QUIC and Noise,
  for one std-only function. That function, `reach::is_public`, now lives
  in `syndeo-reach`. `syndeo-net` re-exports it at the same path, and the
  code is unchanged. The runtime's dependency tree went from **261 to 135
  crates**, and none of the remaining advisory crates are in it.

### Chromium pin
- Chrome for Testing Stable 159.0.8154.59 (revision 1739869), linux64 and
  linux-arm64.
- SHA-256 values were computed by streaming each archive through `shasum`
  on this host, without writing or running it. Byte counts match the
  server's `Content-Length`.
- `ci/runtime/fetch-chrome.sh` verifies before unpacking. It was tested on
  a stand-in archive through `file://`: it accepts the correct archive,
  refuses one with a single appended byte, and refuses an unknown platform.

### Workspace (ledger 20)
- `cargo fmt --all --check`: ok.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: ok.
- `cargo test --workspace --locked --no-fail-fast`: every test binary
  passes except `syndeo-keystore`'s unit tests, where 11 fail:
  - 3 in `idle`, 7 in `keystore`, 1 in `session`;
  - every failure is `ScreenLocked` or `Locked`, because this Mac's
    screen was locked during the run;
  - **the same 11 fail identically on an untouched export of `83e1814`**,
    so the cause is the environment, not this branch;
  - CI runners have no screen lock.
- The macOS-only gated tests (`SYNDEO_WEBKIT_UI_TEST`,
  `SYNDEO_KEYCHAIN_TEST`, `SYNDEO_KEYSTORE_KEYCHAIN_TEST`) were not run.
  Their gates were unset, as required on a non-disposable machine.

### Not done, and why
- **No real browser has run.** There is no authorized Linux host, and the
  CI job needs a pushed branch: #83. Three functions in
  `chromium.rs` are compiled only on Linux: the process-group listing, the
  sandbox report, and the resource reader, all `/proc` readers.
- They **are now type-checked and clippy-clean (`-D warnings`) for
  `x86_64-unknown-linux-gnu`**, tests included. This used `cargo
  check`/`clippy` with Apple clang building `ring`'s C freestanding
  (`--target=x86_64-unknown-linux-gnu -DRING_CORE_NOSTDLIBINC=1
  -ffreestanding`). Nothing was linked, and no artifact came from it.
- ARM64 Linux was not checked: `ring`'s ARM64 assembly doesn't build that
  way.
- Swift and Kotlin clients: planned (`integration.md` is their
  specification).
- The customer workflow in the customer's own repository: its location
  and write authority are not established (R-17).

## 2026-12-13, later: Chromium removed

The founder set an architecture constraint: Syndeo does not install,
download, bundle or depend on Chromium, Chrome, Chrome for Testing, CEF, or
anything that downloads Chromium indirectly. A dependency policy on vendors
followed. Commit and push were authorized for the corrected branch and a
draft PR; no merge, deployment or release.

### Removal audit
- **Nothing was running.** No Chromium process existed. No CI run had
  happened, because nothing was pushed.
- **Removed from the branch:**
  - the backend: `cdp.rs`, `chromium.rs` and `page.rs`;
  - `tests/chromium.rs`;
  - `ci/runtime/chrome-for-testing.json`, `fetch-chrome.sh` and
    `allow-userns.sh`;
  - the workflow's library, download, sandbox, browser-test and benchmark
    steps.

  None of it was ever committed. A source-only archive is kept outside the
  repository, so uncommitted work is not lost.
- **No Chromium binary was ever on disk.** The pin's hashes had been
  computed by streaming `curl` into `shasum`.
- **The stand-in test archive was removed.** It held a 20-byte text file
  named `chrome` and was used to test the download script.
- **The compiled Syndeo code of the removed module was removed:** a
  scratch Linux type-check target (582 MB) and 1,036 `chromium-*`
  artifacts of the old test in the build directory.
- **Not touched:** personal browsers, and a Playwright cache in the user's
  home directory that belongs to another project.

### Kept, and made engine-neutral
- **`procs.rs`.** These used to be the Linux `/proc` helpers inside the
  launcher. They cover process-group signalling, membership, resource
  use, and the sandbox report:
  - The report now asks the engine which processes hold web content.
  - It still fails closed.
  - It has 3 unit tests.
  - Its Linux-only code is clippy-clean (`-D warnings`) for
    `x86_64-unknown-linux-gnu`, with the same freestanding `ring` setup as
    before. That is a type-check only; `ci.yml` builds and runs it on
    Linux.
- **The engine interface (`engine.rs`) and `redact`.**
- **The runtime records each session's process group** in
  `sessions/<id>/engine.pgid`. That is how operators and the real-browser
  tests find a session's processes without knowing the engine.
- **`--engine` is now required.** Its only value is `mock`; nothing
  defaults to it.
- **The real-browser tests became `tests/browser.rs`.** They are the same
  requirements, without Chromium specifics:
  - The engine is named by `SYNDEO_BROWSER_ENGINE`. The tests refuse
    `mock`, and fail when it is unset.
  - Process checks use the recorded process group instead of Chromium's
    command line.
  - `bench.rs` changed the same way.
- **CI (`runtime-linux.yml`).** It no longer installs anything:
  - an ARM64 job runs clippy and the runtime crates' unit and contract
    tests on the mock;
  - the reproducibility job stays.

### Found and fixed in the same pass
- **Persistence.**
  - The rename in each atomic write wasn't followed by a directory flush,
    so a power loss could undo it. It was also done three ways in three
    places. It is now one `util::write_atomic`: a fresh 0600 file, flushed,
    renamed, then the directory flushed. It is used for session state, the
    apps file and audit pruning.
  - **A deleted session could come back.** Deletion removed the directory
    without first recording the deletion. At start, a `deleted` record was
    skipped but its directory, profile included, was left in place. Now
    deletion is recorded durably first; at start, a `deleted` record
    finishes the deletion; and a directory left by a creation that never
    wrote state is removed. Unreadable state is still left in place.
  - New contract test: `interrupted_deletions_and_creations_are_finished_at_start`.
    It was mutation-checked in a disposable copy: with the old `deleted`
    handling restored, it fails at "the deletion was finished".
- **The 16 MiB request-body cap had lost its only test**, which had gone
  with the CDP code. New contract test: `an_oversized_request_body_is_refused`.
- **The lock file had re-picked two unrelated records.** The `cargo update
  -p …` for the patch updates had changed `data-encoding-macro-internal`'s
  dependency from `syn 3.0.5` to `syn 1.0.109`, and so added a `quote` edge
  to `syn 1.0.109`. Both were restored byte-for-byte from `83e1814`, and
  `cargo metadata --locked` accepts the result. Compared record by record
  with `83e1814`, only these differ now:
  - the four intended patch updates and `form_urlencoded`;
  - four new workspace crates;
  - `syndeo-net`'s edge to `syndeo-reach`.
- **The workflow triggers missed some inputs.** The push trigger didn't
  watch `crates/syndeo-reach/**`, `Cargo.lock` or `Cargo.toml`, and neither
  trigger watched the root `Cargo.toml`. Both now watch the same eight
  paths.
- **`thiserror` was unused** once the launcher was gone, and was removed.

### Dependency policy
- `syndeo-runtime` and `syndeo-runtime-client` take random bytes from
  `getrandom` 0.3 directly instead of `rand` 0.8. `rand`'s ChaCha backend
  brought `rand_chacha`, `ppv-lite86` and `zerocopy`; the dependency audit
  flagged `zerocopy`.
  The lock file gains no new package for this.
- Checked with every edge kind (normal, build and dev) on Linux and macOS,
  the runtime crates no longer reach any crate the audit flagged except
  `ring`, which is referred to the founder.
- The runtime's tree is now 128 registry crates (`licensing.md`).
- The rest of the workspace audit is reported to the founder separately.

### Checks after the removal (macOS host)
- `cargo fmt --all --check`: ok.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: ok.
- `cargo test --workspace --locked --no-fail-fast`: **785 passed, 0
  failed, 20 ignored**.
  - Of the ignored tests, 10 are the blocked real-browser requirements
    (`browser.rs` 9, `bench.rs` 1). The rest are existing tests that
    run alone by design.
  - `syndeo-keystore`'s unit tests passed this time (63), because the
    screen was unlocked.
- Runtime crates: core 31, runtime unit 13, contract (`api_mock.rs`) 11,
  reach 3. All pass.
