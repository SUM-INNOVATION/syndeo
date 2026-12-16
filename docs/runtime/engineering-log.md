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
  infrastructure, and pre-existing findings.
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
- The rest of the workspace audit was reported to the founder. Its findings
  are now public, as the open items in `docs/dependency-policy.md`.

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

## 2026-12-14: review findings reconciled

The founder's review reported four findings. They are reconciled here, and
commit and push remain authorized for this branch only.

### Persistence failures (finding 1): fixed
- **Before.** `Session::persist` logged a failed write and carried on.
  `execute` dispatched whether or not the admission record was on disk, and
  a result that could not be written was still reported as done.
  Directory flushes and deletion recovery, fixed earlier, address different
  failure modes.
- **Now.** ADR 0003, "When state cannot be recorded":
  - An admission is written before dispatch, or the request is refused with
    the new `state_not_durable` (retry: safe), and nothing reaches the
    browser.
  - A result that cannot be written is `outcome_unknown` and never runs
    again.
  - A session whose state cannot be written admits nothing that acts. Its
    status says `state_durable: false`.
  - Control changes that grant are written first, or refused. Changes that
    take authority away apply at once, with `durable: false` in the
    response.
  - Keys for operations without a session (`create_session`) were held in
    memory only, so a restart forgot them. They are now in
    `state/idempotency.json`, written the same way.
- **Found while testing.** A retried key whose outcome was unknown was
  answered `state_not_durable` while storage was failing. That tells the
  client nothing happened, about an action that may have. Keys already seen
  are now answered from their record before storage is consulted.
- **Tests.** `tests/persistence_faults.rs`: 5 contract tests. They inject
  faults at the write, flush, rename and directory-flush stages, include
  restarts, and check what the mock engine received from its action log.
  - The fault hooks and the action log exist only with the
    `fault-injection` feature. A release build has neither.
  - 7 mutants, each removing one rule in a disposable copy, were all caught.
    The unmutated copy passed, and the real worktree was byte-identical
    afterwards.
- **Not tested.** Real disk failure and power loss.

### Lock file (finding 2): kept
The two restored records are unchanged, and every check runs with
`--locked`.

### Workflow triggers (finding 3): fixed
- Both lists now also watch `crates/syndeo-net/**`.
- `ci/runtime/check-triggers.py` runs first in the ARM64 job. It fails if:
  - the two lists differ;
  - they miss any workspace crate the runtime builds from (from
    `cargo metadata`), the manifest, the lock file, `ci/runtime/**` or the
    workflow;
  - `syndeo-net/src/reach.rs` stops being only the re-export, so a second
    classifier would exist.
- Four mutants of the workflow and of `reach.rs` were all caught.
- The ARM64 job also runs clippy and the fault tests with `fault-injection`.

### Documentation (finding 4): fixed
- **Mechanisms versus established properties.** `security-model.md` now
  separates the two, and `deployment.md` matches:
  - no engine has run;
  - profiles and state are not encrypted by the runtime;
  - residency and the absence of vendor calls are code properties, not
    demonstrated.
- **Estimates.** `roadmap.md` now has separate estimates for first launch,
  API integration, visualization and input (with the viewer), isolation, and
  hardening. They total 16–33 weeks. That is not a schedule.

### The engine assessment (ADR 0005)
- **Gecko was added, and all candidates were re-cited at immutable refs.**
  - Gecko at Firefox ESR 153.9, `ddb95fa1`.
  - WPE WebKit 2.54.4 at `eee64692`; WebKitGTK 2.54.4 at `9b6e0c31`.
  - Ladybird at `7ccae80e`; Servo at 0.5.0.
- **Sources only.** Nothing was installed, built or run. The key build-file
  lines were checked again by hand at those commits.
- **Result:** none has a maintained configuration that meets the
  dependency policy.
  - Gecko's Google components and imported Chromium/V8 code sit in its 2D
    graphics, RegExp engine, IPC and seccomp sandbox, and no build option
    removes them.
  - A Gecko build with every removable item removed loses WebRTC and media
    capture, crash reports, the updater and DRM, and still fails.
- **A correction.** The earlier text said WebKit forces Skia on. It
  defaults Skia on, and with Cairo set off Skia is the only 2D backend.
- **Option 1, no Linux browser for now, stands.**

### Limits on the API's own resources
- **The session limit could be exceeded.** It was checked under a read lock
  and the session inserted later, so creations racing on different threads
  could both pass the check.
  - Measured first, with a new contract test (24 racing creations, limit
    2): **3 sessions were created in each of 3 runs.**
  - Now a count of creations in flight is locked while the check counts
    and reserves a place. The place is given back on insertion or failure,
    and the count is always locked before the session map. The test passes
    in 5 rounds × 3 runs.
- **Connections.** The API server had no cap on open connections, and no
  time limit for a request head. hyper's 30-second default needs a timer,
  and none was set. A failed `accept` looped at once.
  - Now there is a connection cap (`--max-connections`, default half the
    open-file limit), and the excess is closed before TLS.
  - A request head must arrive within `--header-timeout-s` (30 s by
    default).
  - A failed accept pauses for a second, as axum 0.8's server and hyper
    0.14's listener do.
- **Mutation checks** in a disposable copy:
  - Removing the connection cap fails its test.
  - Removing the timer fails its test.
  - Not counting creations in flight fails the race test. That is the
    original bug.
  - Releasing the count between checking and reserving **survives**. It
    leaves a window too narrow for the test to hit; the original, wider
    window was hit every time.
- **Not done yet:**
  - per-tenant session quotas and per-credential rate limits;
  - a time limit on a slow request body;
  - connection limits in each session's egress proxy.

## 2026-12-14, later: request, tenant, credential and egress limits

The four limits left open above, in the order the owner set.

- **A slow request body.** A body now has to start within 20 s and keep up
  500 bytes a second. Those are Apache httpd's mod_reqtimeout defaults
  (`body=20,MinRate=500`): each 500 bytes received earns another second.
  - A body that falls behind is answered with a new error, 408
    `request_timeout` (retry: safe). Nothing is executed, and the
    connection closes, since the rest of the body may still be coming.
  - The body is read only after authentication, so only a credential
    holder can send one slowly.
- **Per-credential limits.** These are keyed by the token's hash. An
  application's agents and people each have their own token, so one of
  them cannot starve the others. There are two limits:
  - **Requests in flight** (default: twice the session limit). A request
    counts from authentication until its response, including while its body
    arrives, so the in-flight limit also bounds slow bodies. Event streams
    are not counted.
  - **A token-bucket rate**: 50 a second, bursts of 100. A request refused
    for having too many in flight spends no token.

  Past either limit the runtime answers 429 `rate_limited`, with
  `Retry-After` and the limit in the error's detail. The numbers are
  provisional: no agent's request pattern can be measured without an
  engine.
- **Per-tenant session quotas.** An operator can set a tenant's quota in
  the applications file, with `set-tenant-quota`. Otherwise a tenant gets
  the session limit shared evenly among the file's tenants, rounded up.
  - The quota is counted and reserved under the same lock as the session
    limit, so racing creations cannot pass either.
  - The quota is checked first: it is the cause the tenant can act on, and
    reporting it says nothing about other tenants.
  - Lowering a quota closes nothing.
- **Egress connections.** Each session's egress proxy holds at most a
  share of the descriptors: an eighth of the open-file limit, divided among
  the sessions, and at most 256. A connection beyond that is closed and
  recorded as a refusal.
  - The runtime warns at start when the share is under 32.
  - At start the soft open-file limit is raised to the hard limit, as Go
    programs do. The original limit is kept for browsers, which may rely on
    `select(2)`.
- **Found while reading the egress proxy (T11a):** each proxy accepts any
  loopback connection. Another session's browser, or any local process,
  could therefore reach it and be judged by that session's policy.
  Per-session network namespaces (#85) close this. It is recorded as a
  gap, not fixed here.
- **Tests:**
  - A new contract test for each limit, against the runtime process over
    TLS:
    - a stalled body is cut off, and a slow body above the rate is read
      whole;
    - requests in flight per credential, with `Retry-After`, and the other
      credential unaffected;
    - the rate;
    - tenant quotas, by default share and by an operator's quota, which
      wins;
    - racing creations within one tenant.
  - Unit tests for the token bucket, the egress cap and the open-file
    limit.
  - The earlier race test now passes explicit per-credential and
    per-tenant limits, so it still races the runtime's own limit.
- **Mutation checks**, in a disposable copy. All nine mutants were killed,
  each by the test written for it. The unmutated copy passed, and the real
  worktree was unchanged.

  | Mutant | Killed by |
  |---|---|
  | a body never times out | `a_body_that_stops_is_cut_off_and_one_that_keeps_coming_is_read` |
  | a body earns no time as it arrives | the same test: its slow but steady body is cut off |
  | requests in flight not held | `a_credential_holds_no_more_requests_than_it_may_and_others_go_on`, and a unit test |
  | no token spent | `a_credential_sending_too_fast_is_told_when_to_retry`, and two unit tests |
  | no `Retry-After` | `a_credential_holds_no_more_requests_than_it_may_and_others_go_on` |
  | no tenant quota | `a_tenant_at_its_quota_is_refused_and_another_is_not`, `racing_creations_never_pass_a_tenant_quota` |
  | a tenant's creations in flight not counted | `racing_creations_never_pass_a_tenant_quota` |
  | operator quotas ignored | `a_tenant_at_its_quota_is_refused_and_another_is_not` |
  | no egress cap | `egress::tests::the_proxy_holds_no_more_connections_than_its_limit` |

## 2026-12-14, later: vendor follow-ups and the TLS assessment

- **Four draft PRs against main**, none merged:
  - #93 removes Google Public DNS.
  - #94 removes Google, Bing and Startpage from search, and makes search
    Off until someone chooses. DuckDuckGo is not cleared: its own pages say
    its results come largely from Bing and most of its ads go through
    Microsoft's ad network. Brave Search's default AI answers come from
    models it does not name.
  - #95 removes Google hosts from tests and release checks. The HTTP/2
    probe was kept, measured and made explicit.
  - #96 rewrites the README's Chrome and YouTube instructions.

  None of them makes Syndeo free of Google or Microsoft.
- **`ring` gets no exception.** `docs/tls-provider-assessment.md` reads
  six candidates at pinned versions. None is cleared as it stands. The
  closest is OpenSSL 3.5 LTS built without its BoringSSL-derived X25519,
  Ed25519, ML-KEM and ML-DSA code, used through rustls-openssl. The other
  costs are a patched hickory and our own quinn glue. Each option needs an
  owner decision, listed there.
- **New open items from that reading:**
  - curve25519-dalek, used for Ed25519 by the keystore, marks portions as
    derived from Go's ed25519.
  - simd-adler32, used by `syndeo-ui`'s PNG decoding, says its aarch64 NEON
    code is converted from Chromium's zlib. It ships in the macOS package.
    The runtime does not use it.

## 2026-12-14, later: the human viewer, against synthetic frames

Directed by the owner: the missing engine does not block the viewer's own
behaviour. `viewer.md` has the rules and what the tests do and do not show.

- **The synthetic frame source.** The mock engine's frames were the bytes
  `mock-frame-N`, labelled as JPEG. They are now real images: 640 by 400
  PNG test cards, labelled across the top `SYNTHETIC FRAME - NO BROWSER`,
  showing the last pointer position the engine received and never typed
  text. A card is encoded again only when what it shows changes. One was
  read back by macOS's `sips` as well as by the tests' reader.
- **An encoder without vendor code.** The `png` crate, already in the lock
  for the desktop UI, was not used: it needs `fdeflate`, which needs
  `simd-adler32`, whose aarch64 code is converted from Chromium's zlib.
  The runtime writes the PNG chunks itself, with miniz_oxide (its `simd`
  feature off) and crc32fast. That adds two dependency edges to the lock
  and no new package. `simd-adler32` is now an open item for `syndeo-ui`.
- **The viewer** is in the Rust client. It:
  - streams with the person's own credential;
  - keeps only the latest frame;
  - reconnects by itself with doubling, randomised waits, and stops for
    good on a refusal that time will not change;
  - never takes control by itself;
  - sends input in order, aimed at the epoch and viewport the person saw.
  The client also gained `pointer` (send pointer input), which it lacked.
- **Tests:** six contract tests against the runtime process over TLS, one
  through a relay that cuts every connection and then refuses new ones.
  Each passed three runs in a row. Three unit tests cover the waits, the
  refusal classes and the control-view ordering. Two more cover the card.
- **Mutation checks**, in a disposable copy. All eight mutants were
  killed. The unmutated copy passed, and the real worktree was unchanged.

  | Mutant | Killed by |
  |---|---|
  | the viewer never reconnects | the dropped-connection, revocation and private-mode tests |
  | the viewer resumes control by itself | `a_dropped_connection_leaves_control_with_nobody_until_the_person_resumes` |
  | every refusal is retried | the credential, revocation and private-mode tests, and a unit test |
  | input numbering is not resynchronised | `the_persons_input_reaches_the_engine_and_shows_in_the_next_frame` |
  | an older control view replaces a newer one | `viewer::tests::an_older_control_view_never_replaces_a_newer_one` |
  | a control call's answer is not shown | the input and dropped-connection tests |
  | the engine ignores pointer input | four of the six contract tests |
  | frames carry no label | the credential test, and the card's unit test |

  Not covered: the viewport fence from the viewer's side, since the mock's
  viewport never changes.
- **A guard in the runtime's CI** fails if any crate that the policy keeps
  out of the runtime (simd-adler32, zerocopy, aws-lc, zstd-sys, mozangle,
  the font crates, brotli) reaches its dependencies by any path, for any
  target. It passed on this tree, and failed on a copy with miniz_oxide's
  `simd` feature turned on.
- **What this does not show:** anything about a browser, frame rate or
  latency, viewport changes (the mock's never changes), touch and IME
  input, or a person-facing interface. The native clients are to carry the
  interface.

## 2026-12-14, later: a network namespace per session (#85)

- **How.** `--network-isolation namespace` (Linux) gives each session an
  unprivileged user namespace and network namespace (`netns.rs`).
  - A process with more than one thread is refused a new user namespace,
    so the runtime's own binary runs as a single-threaded helper,
    `syndeo-runtime session-net`. It:
    1. unshares both namespaces;
    2. maps the runtime's user and group IDs to themselves, so nothing
       inside is root;
    3. brings loopback up and opens the session's proxy socket there;
    4. passes the socket and handles to both namespaces back over a Unix
       socket (`SCM_RIGHTS`), then exits.
  - The proxy accepts inside and connects out from the runtime's
    namespace. An engine starts its processes inside with
    `SessionNet::enter` (setns between fork and exec).
  - No virtual Ethernet pair, route or firewall rule is needed: the
    namespace has nothing to route to.
- **Evidence, Linux CI (ARM64, runtime-linux run 49467513444).** A probe process
  started inside one session's namespace found:
  - its own proxy reachable, and through it an allowed site answering 200;
  - another session's proxy refused;
  - a service on the host's loopback refused;
  - a TEST-NET address unreachable;
  - only a loopback device;
  - the runtime's user ID, not root;
  - a namespace different from the host's.

  The runtime ran with the flag, starting and deleting sessions.
- **AppArmor.** The ARM64 Ubuntu 24.04 runner restricts unprivileged user namespaces; its CI step says so, loads a profile granting `userns` to the built runtime binary only, and `aa-status` lists it. The test process, which only joins namespaces, ran with no profile of its own.
- **Found on the way:** the probe first listed `/sys/class/net`, which
  shows the devices of the namespace that mounted `/sys`. It reported the
  host's `eth0` and `docker0` from inside. Asked over netlink, the
  namespace has only `lo`.
- **Not done:**
  - Mutation checks: the code runs only on Linux CI.
  - An engine started inside: none exists.
  - The default stays `none`, since the mock opens no connections.
  - Unix sockets on the filesystem are not separated by network
    namespaces; the engine's sandbox must cover them (R-03).

## 2026-12-14, later: the Swift client

- **What.** `clients/swift`, a Swift package for macOS 13+ and iOS 16+. It
  uses only Foundation and Security, and has no third-party dependencies.
  - Every operation and error code is in `Generated.swift`, rendered from
    the server's tables. `the_swift_client_carries_the_tables` fails when
    they differ.
  - Typed helpers cover sessions, actor tokens, navigation, observation,
    input, control and streams. The client generates idempotency keys,
    keeps errors' `retry`, `detail` and `Retry-After`, reads the epoch from
    every answer, and parses server-sent events as the WHATWG specification
    does.
- **How it is tested.** `tests/swift_client.rs` starts the runtime binary
  with the mock engine and a certificate a test CA issued. It runs
  `swift test` with the runtime's address, that CA, another CA and both
  tenants' tokens, and fails if the live suite was skipped. The live tests:
  - the mock names itself and says it is unsandboxed;
  - a server certificate from another CA is refused, and so is one the
    system does not trust;
  - a name the certificate does not carry is refused, though its CA is
    trusted;
  - one key creates one session, a changed body under it is
    `idempotency_key_reused`, and another tenant gets `not_found`;
  - an agent acts at its epoch; after a person's takeover its input is
    `stale_epoch`, then `not_controller`; the application cannot preempt
    the person; answers carry the new epoch;
  - in private mode the agent and the application get
    `observation_revoked`, and the person still reads the page;
  - a person's 8 streams (a session's limit) all show frames at once.
    20 requests are answered meanwhile. A control event follows a
    takeover, the person's pointer shows in a later frame, and input out
    of order is refused.
- **Found on the way:**
  - **Trust on streams.** Streaming tasks (`bytes(for:)`) put the
    server-trust challenge to the task-level delegate method. With only the
    session-level one, the stream fell back to the system's trust and was
    refused (-1202) while requests passed. The client now answers both.
  - **A stream cap.** The runtime speaks HTTP/1.1, so each stream holds a
    connection. URLSession's usual cap of 6 a host would have held a
    seventh stream back until another ended. The stream session's cap is
    raised.
  - **Certificates.** Apple's TLS policy refuses certificates valid for as
    long as rcgen's defaults (to the year 4096). The harness issues a
    30-day certificate with the serverAuth usage from a CA of its own.
  - **A documentation error.** `api.md` said the transport was "HTTP/1.1 or
    HTTP/2"; the server offers only HTTP/1.1, and now says so.
- **Mutation check.** In a disposable copy with its own target directory,
  each mutant was built and run through `swift_client.rs`. The unmutated
  copy passed, and afterwards the real tree's sources matched the copy
  byte for byte.

  | Mutant | Caught by |
  |---|---|
  | trust evaluation skipped | other CA refused; host name refused |
  | host name not checked | host name refused |
  | no task-level trust handler | the stream test |
  | no idempotency key sent | takeover, private mode, stream tests |
  | epoch not read | takeover |
  | streams on the request session | the stream test |
  | stream session capped at 6 | the stream test |
  | events never dispatched | the parser's unit tests; the stream test |

  Not covered: trusting the system's roots as well as the given CA. The
  test CA is in no system store, so nothing here can tell the difference.
- **Not done:**
  - a viewer like `viewer.rs`: reconnection, input order, takeover;
  - any run on iOS;
  - a person-facing view.
- **Kotlin, not started.** The Kotlin Foundation's own pages
  (kotlinfoundation.org, read 2026-12-14) list Google as a founding member
  beside JetBrains. Google holds 2 of the 7 board seats, and the board
  appoints the Lead Language Designer and the Language Committee. That
  makes Kotlin a project a prohibited vendor co-governs, not one that
  merely contains its contributions. It is recorded in
  `dependency-policy.md` and awaits a decision.

## 2026-12-15: the JVM client, in Java

- **Decision.** Kotlin is not cleared under the dependency policy, so the
  JVM client is written in Java on the JDK's own `java.net.http.HttpClient`.
  It is a JVM SDK. It has not been built or run for Android, Kotlin
  Multiplatform or mobile, and nothing here suggests it would work there.
- **What.** `clients/java`, for JDK 17 and later.
  - Every operation and error code is in `Operation.java` and
    `ErrorCode.java`, rendered from the server's tables.
    `the_java_client_carries_the_tables` fails when they differ.
  - Typed methods cover sessions, actor tokens, pages, input, control and
    streams. `call` and `callAsync` reach any operation. Models are records
    and sealed interfaces, and no Jackson type is public.
  - A call the API would refuse is not sent (`NotSentException`).
    Consequential calls get a fresh idempotency key, and nothing is retried
    by the client. A `TransportException` gives the key that was sent and
    what the operation allows without an answer.
  - Streams use a second `HttpClient`, each read on its own thread. The
    newest 8 frames are kept for a slow reader; control, revocation and end
    are never dropped.
  - Trust is the JDK's CAs, or exactly the CAs given. Certificate and host
    name are verified either way.
  - Chosen, not measured: 10 s beyond the deadline for an answer (as the
    Swift client), and 30 s of silence before a stream fails (six missed
    keepalives).
- **Dependencies** (`dependency-policy.md`):
  - Jackson 3 for JSON (tree model only).
  - JUnit 6 for tests. Its jar holds ten Kotlin-compiled classes and no
    Kotlin library. (Written here first as two, counting only the two
    top-level classes; corrected 2026-12-16.) They were assessed narrowly
    on 2026-12-15: ten present in the jar, none loaded
    (`dependency-policy.md`).
  - Azul's Zulu JDK 17 and 21 for CI. Temurin is not used: Adoptium lists
    Microsoft as a strategic member.
  - No Maven (its core depends on Guice and Guava) and no Gradle.
    `build.py` drives `javac`, `java` and JUnit's launcher, and checks each
    download against its SHA-256 in `deps.lock`. The client compiles with
    `--release 17` and every lint warning an error.
- **How it is tested.** `tests/java_client.rs` starts the runtime binary
  with the mock engine and a certificate a test CA issued. It runs the unit
  tests and `LiveTest` once per JDK. It fails unless JUnit reports nothing
  failed, aborted or skipped, and every `@Test` in `LiveTest.java` recorded
  a pass. The live tests:
  - the mock names itself and says it is unsandboxed;
  - another CA, the JDK's CAs, and a name the certificate lacks are all
    refused at the handshake;
  - one key makes one session, a changed body is `idempotency_key_reused`,
    and the other tenant gets `not_found`;
  - an agent is fenced by a takeover (`stale_epoch`, then
    `not_controller`), the application cannot preempt the person, and
    answers carry the epoch;
  - private mode:
    - the agent's stream is revoked and ends;
    - the agent and the application are refused, and the agent cannot
      start a stream;
    - the person keeps seeing;
    - after the person leaves, the agent stays refused until the person
      allows observation again;
  - 8 streams with 20 requests answered meanwhile, PNG frames, a control
    event after a takeover, a pointer move shown in a later frame, and
    input out of order refused;
  - a closed stream gives its place back, and a ninth start is
    `resource_exhausted` until then;
  - a holder whose only view drops becomes `disconnected`, and takes
    control back by reconnecting;
  - completion ends the stream with `ended`;
  - through a TLS-terminating relay that forwards a create and drops the
    answer: the client does not resend by itself. Sent again with the
    reported key, the runtime returns the same session, and exactly one
    exists;
  - a relay that never answers: the client times out at the deadline plus
    margin (about 11 s for a 1 s deadline), and nothing ran;
  - the runtime's own deadline answers `timeout` (504, `reconcile`);
  - cancelling a `callAsync` future and interrupting a blocked call both
    close the connection (the relay sees it hang up). The interrupt is
    kept, and the client works afterwards. (Made precise later the same
    day: this shows the client stops waiting and hangs up. It does not show
    that the runtime cancelled or undid anything, and the runtime offers no
    way to do either.)
- **Found on the way: a runtime defect.** When a session completed, agent
  and application streams were told `revoked` ("observation is not allowed
  now"), not `ended`. The stream task checked observation before checking
  the phase, and agents may not observe an ended session. The first CI
  run (runtime-clients 49683542034, JDK 17) passed 32 of 33 tests and
  failed this one. Fixed in 731483a: the end is checked first.
  `completion_ends_every_stream` covers agent, person and application
  streams; it failed before the change and passes after.
- **Result.** runtime-clients run 49684323339 at 731483a. The Java job ran
  33 tests on each of Zulu 17.0.21.1 and 21.0.13.1: 33 passed, 0 skipped,
  aborted or failed. All 14 live tests were recorded on both. The Swift job
  passed in the same run.
- **Not done:**
  - **No mutation check.** This Mac has no JDK and none was installed, and
    no mutant was pushed. The tests' power to catch defects is shown only
    by the defect above.
  - **Trust:** as with Swift, trusting the JDK's CAs as well as the given CA
    is not distinguishable here, since the test CA is in no system store.
  - **Other gaps:** no viewer like `viewer.rs`; nothing on Android or
    mobile; nothing about a real browser.

## 2026-12-15, later: the Java SDK with Java alone, Java mutants, JUnit's Kotlin classes

What changed, on draft #89. This section was written before the change's
one CI run; the run's results are in the next section.

- **Building and using the SDK needs only Java.**
  - `clients/java/BuildSdk.java` runs with the JDK's source launcher and
    drives the JDK's own `javac`, `jar` and `javadoc`.
  - It fetches the SDK's three Jackson jars from Maven Central, checked by
    SHA-256. It makes the jar, the sources jar and the javadoc jar, with
    `LICENSE`, `DEPENDENCIES.md` and `SHA256SUMS`.
  - Entries are added in sorted order and dated from `sdk.properties`
    (`jar --date`, JDK 19+), so the same source and JDK give the same
    bytes.
  - The class jar is checked: it holds only the SDK's package and
    `META-INF`, and no class that refers to `java.lang.Process`.
  - The javadoc is checked: it loads nothing from another host.
  - `deps.lock` now says which jars the SDK needs at run time (role `sdk`:
    Jackson) and which only the tests use (role `test`: JUnit). JUnit is
    never packaged.
  - `build.py` stays as CI's test driver, in Python. Python is not part of
    building or using the SDK.
- **A project of its own uses the jars.**
  - `clients/java-consumer` is compiled with javac against the built jar
    and Jackson's, and run against the runtime with the mock engine.
  - It covers: one session for one key sent twice, an agent's typing
    verified, a PNG frame, completion ending the stream, and deletion.
  - `tests/java_sdk.rs` runs it on JDK 17 and 21, in Debian's slim
    container image. The image is pinned by digest, and the test first
    checks it has no Python.
  - CI builds the SDK in the same image, twice, and requires the two to be
    byte for byte the same.
  - The jars are uploaded as the `java-sdk-candidate` artifact for review.
    Nothing is published, tagged or released.
- **Test sources:** now compiled with `-Werror` too. No lint group was
  disabled; the existing tests had no warnings.
- **Live tests are required by name.** `java_client.rs` lists the 14. It
  fails if `LiveTest.java` declares a different set, or if any of them did
  not pass. Before this, a test that lost its `@Test` stopped being counted.
- **JUnit's Kotlin-compiled classes** (`dependency-policy.md`, "a narrow
  assessment"). The jar is kept as published.
  - Its ten Kotlin-compiled classes come from `Assertions.kt` and
    `ArgumentsAccessor.kt`. There is no Kotlin library in the jar, the lock
    or any class path.
  - CI now logs class loading. It fails if any of the ten classes, or any
    `kotlin.*` class, loads.
- **Java mutants** (`ci/runtime/java-mutants.py`), on JDK 21 in CI. Nine
  mutants, each run in its own copy of `clients/java` with its own build
  outputs, after an unchanged baseline must pass:

  | Mutant | What it breaks | Must be caught by |
  |---|---|---|
  | `chain-unverified` | any certificate chain accepted | `otherAuthoritiesAreRefused`: the handshake must fail, but the call reaches the runtime, which refuses the test's unused token (caused by `ApiException: capabilities: unauthenticated: …`, exactly; any other `ApiException` does not count) |
  | `hostname-unchecked` | chain checked, host name not | `theHostNameIsChecked`: as above, the same exact cause |
  | `fresh-key-after-loss` | a lost answer reports a new key | `aLostAnswerIsRetriedWithTheSameKey`: a second session |
  | `stale-epoch-refreshed` | typing sent at the session's current epoch | `takeoverFencesTheAgent`: `not_controller` where `stale_epoch` is due |
  | `revocation-unreported` | `revoked` read as an unknown event | `privateModeWithholdsThePage`: no revocation seen |
  | `completion-reported-revoked` | `ended` read as revoked | `completingEndsTheStreams`: no end seen |
  | `live-test-disabled` | a live test `@Disabled` (JUnit exits 0) | the harness: tests skipped |
  | `live-test-unannotated` | a live test loses `@Test` | the harness: not the required tests |
  | `live-suite-not-selected` | `build.py` leaves LiveTest out | the harness: the required tests did not pass |

  A mutant counts only if it compiled, ended within 15 minutes, and failed
  at its own assertion. A compile error, a hang, a pass, or a failure in
  another way is reported as not caught. Afterwards the source must be
  byte for byte as it was, and git's status unchanged. (Made exact on
  2026-12-16: the next section.)
- **Cancellation, stated precisely** (`clients/java/README.md`,
  `integration.md` rule 3). Cancelling or timing out stops the client from
  waiting and closes its connection. It does not cancel or undo the
  operation on the runtime. The README says what each `ifNoAnswer()`
  allows next.
- **Not done:**
  - **No local run.** There is no JDK on this Mac, and none was
    installed. Every Java result comes from CI.
  - **Nothing published.** The jars are a CI artifact, not a release or a
    Maven Central upload. A POM, a group id and signing are undecided.
  - **The SDK's license** is the repository's `LICENSE` (MIT). Its
    declaration (`MIT OR Apache-2.0` in `Cargo.toml`) is the open question
    in `licensing.md`.
  - Nothing here involves a real browser.

## 2026-12-16: the Java run's results, and the mutant matcher made exact

- **What the first run showed** (runtime-clients run 49693408743, on
  7dd211b):
  - `java`: the client and its tests compiled with `-Werror` on Zulu
    17.0.21.1 and 21.0.13.1. Each ran 33 tests: 0 failed, 0 skipped,
    0 aborted. The 14 required live tests passed on each.
  - Class loading: JUnit's ten Kotlin-compiled classes were present in
    its jar, and none was loaded on either JDK. No `kotlin.*` or
    `kotlinx.*` class was loaded. JUnit's Java `KotlinReflectionUtils`
    loaded, looked for Kotlin by name, and found none.
  - `java-mutants`: the baseline passed, and all nine mutants were caught.
    Afterwards 31 files were byte for byte as before.
  - `java-sdk`: the image had no Python. The SDK was built twice in it,
    with the same `SHA256SUMS`. The consumer finished every step on 17 and
    21, in the same image. The class jar holds the SDK's 109 classes and
    no JUnit, Jackson or Kotlin.
  - The CI workflow (run 49693408772) failed only at `cargo-deny`: 28
    vulnerabilities and one yanked crate. These are the same advisories as
    at 934e682; no lock or manifest changed.
- **The matcher is now exact** (`ci/runtime/java-mutants.py`). The run
  above was judged by a looser one: any `ApiException` passed for the TLS
  mutants, and other tests failing were only recorded.
  - Each mutant lists every JUnit failure it must cause: the intended one,
    and the related ones that run showed.
  - Each failure is pinned by:
    - its test class and method;
    - JUnit's whole assertion line;
    - the test's own line in the trace. `--check` confirms that line
      still holds the assertion, so a moved test is reported before
      anything runs.
  - For the TLS mutants, the cause is pinned too:
    `ApiException: capabilities: unauthenticated: a valid bearer token is
    required`, exactly.
  - A mutant is not caught if:
    - a test fails that is not listed;
    - a listed failure is missing, or fails another way;
    - JUnit counts more failed tests than were read;
    - a container fails;
    - the harness panics other than once with its listed message.
  - Re-judged from the run's saved logs, the nine are still caught as
    intended, and the baseline still passes.

  | Mutant | Also fails, as listed |
  |---|---|
  | `fresh-key-after-loss` | `WireTest.noAnswer`, line 251, `assertTrue(safe.idempotencyKey().isEmpty())`: a call that is safe to send again now reports a key |
  | `revocation-unreported` | `WireTest.streamEvents`, line 148: `Other[type=revoked]` where `Revoked[reason=private mode]` is due |
  | `completion-reported-revoked` | `StreamTest.latestWins`, line 134, and `WireTest.streamEvents`, line 147: `Revoked` where `Ended` is due |

- **The matcher's own tests** (`ci/runtime/test_java_mutants.py`, 28
  tests, standard library only). CI runs them before the mutants. They
  cover:
  - each mutant caught when it fails as listed, including two reports
    copied from the run;
  - the wrong TLS cause, a missing one, and one attached to another test;
  - an unlisted extra failure, a listed one missing or different, counts
    that disagree, and a failed container;
  - a compile error, a timeout and a survivor.

  Loosening the matcher in a disposable copy (ignoring extra failures,
  frames, causes or counts) fails them.
- **Kotlin count corrected.** The 2026-12-14 entry said two Kotlin-compiled
  classes. There are ten: ten present in JUnit's jar, and none loaded.

