# Acceptance ledger

## Levels

The levels, in order:
1. **planned**: designed, no code.
2. **implemented**: code exists and compiles.
3. **unit**: in-process tests pass.
4. **contract**: the runtime binary is run as a separate process over TLS,
   driven by the Rust client, with the deterministic mock engine. That
   proves API, control, fencing, privacy, idempotency, tenancy, persistence
   and deletion rules, and **nothing about a browser**.
5. **requirement-written**: an engine-neutral real-browser test exists
   (`browser.rs`). It is ignored by default, refuses the mock, and fails if
   no real engine is configured. **It is blocked**: no browser backend is
   permitted yet (ADR 0005).
6. **browser-executed**: that test has passed against a permitted real
   browser on authorized Linux infrastructure.
7. **production-validated**: proved in a production deployment.

## Where things stand

Dated 2026-12-13, branch `runtime/phase0`.

**No item is browser-executed, and none can be yet.** The Chromium backend
was removed on 2026-12-13 by an architecture constraint: Syndeo does not
install, download, bundle or depend on Chromium, Chrome, Chrome for
Testing or CEF. The candidate engines are assessed in ADR 0005, and none
meets the dependency policy in any maintained configuration. That is the blocker, #83. The mock engine's results never
count as browser results.

Test files cited below:
- `api_mock.rs` = `crates/syndeo-runtime/tests/api_mock.rs`
- `browser.rs` = `crates/syndeo-runtime/tests/browser.rs`, the
  engine-neutral real-browser requirements (engine named by
  `SYNDEO_BROWSER_ENGINE`, never `mock`)
- `bench.rs` = `crates/syndeo-runtime/tests/bench.rs`
- `control.rs` etc. = unit tests in `crates/syndeo-runtime-core/src/`
  and `crates/syndeo-runtime/src/`

The owner of every engineering next step is the implementation engineer.
Founder decisions are marked.

## Ledger

| ID | Requirement | Evidence (tests) | Level reached | Next step |
|---|---|---|---|---|
| 01 | Linux browser starts without physical human presence | `browser.rs::the_continuous_demonstration` asserts the named real engine, `sandboxed == true` and `lifecycle == running`, with no display and no person present. The sandbox check is engine-neutral: every web-content process under seccomp-BPF and in its own PID namespace, from `/proc`, failing closed (`procs::verify_sandbox`; unit: `a_report_is_verified_only_when_every_content_process_is_confined`, `verification_fails_closed_without_content_processes`) | unit; requirement-written (blocked) | a permitted backend (#83, ADR 0005) |
| 02 | External application creates an isolated session | `api_mock.rs::the_demonstration_flow_holds_its_rules`: the binary is started as a separate process, over TLS, with an operator-provisioned credential. `browser.rs::sessions_do_not_share_browser_data` adds separate process groups and 0700 profiles | contract; requirement-written (blocked) | #83 |
| 03 | Agent navigates an authorized synthetic website | `browser.rs::the_continuous_demonstration` (synthetic site on loopback, allowed by an operator exception); mock: `the_demonstration_flow_holds_its_rules` | contract; requirement-written (blocked) | #83 |
| 04 | Agent reads and populates a permitted field | the same two tests: `inspect_fields`, then `type` into "Full name" and "Email" | contract; requirement-written (blocked) | #83 |
| 05 | The actual field value is read back and verified | `read_field` returns the DOM value; `verify_field` both matches and mismatches; the site's recorded submission is checked server-side | contract; requirement-written (blocked) | #83 |
| 06 | Authorized user observes the actual live browser remotely | `browser.rs`: a human token's SSE stream yields JPEG frames (bytes start `FF D8`) from the engine's frame capture. Viewer, with synthetic frames (labelled PNG test cards, not a browser): `viewer.rs::a_person_sees_labelled_synthetic_frames_with_their_own_credential_only`, which also shows four wrong credentials getting nothing (`viewer.md`). Stream bounds: `api_mock.rs::stream_tickets_are_bounded_and_single_use` | contract (viewer, synthetic frames); the actual browser: requirement-written (blocked) | #83; then frame rate and latency (`bench.rs`) |
| 07 | Human takes control without losing the session | the continuous demonstration takes control mid-session; the same browser and page continue. Viewer: `viewer.rs::a_person_takes_over_from_the_agent_and_the_agent_is_fenced`. Unit: `people_take_priority_from_every_live_state` | unit; contract; requirement-written (blocked) | #83 |
| 08 | Agent cannot interact during human control | after the takeover, the agent's `type` with the old epoch gets `stale_epoch`, and with the new epoch gets `not_controller`; `navigate` gets `not_controller`. Unit: `agents_cannot_grant_themselves_control`, `random_walks_keep_every_invariant` | unit; contract; requirement-written (blocked) | #83 |
| 09 | Sensitive human interaction remains private | Private mode, adversarial, with the synthetic secret `SYNTH-SECRET-7f3a9c`. After entry, every agent and application observation path returns `observation_revoked`. The agent's open stream ends with `revoked`. The audit log does not contain the secret. Password reads are `Redacted{length}`. Mock: `the_demonstration_flow_holds_its_rules`; viewers: `viewer.rs::in_private_mode_the_person_keeps_viewing_and_the_agent_and_application_see_nothing` (the agent's and application's viewers stop and receive no further frame; the person keeps seeing and acting); real browser: `browser.rs::the_continuous_demonstration`, where the website receives the real value | contract; requirement-written (blocked) | #83 |
| 10 | Human explicitly returns control | `transfer_control{offer}` by the person. Observation stays revoked after `exit_private_mode` until the offer. Unit: `the_application_cannot_give_control_back_after_a_person` | unit; contract; requirement-written (blocked) | #83 |
| 11 | Agent verifies the current state before resuming | the agent reads `get_page_state` and the field values, then `accept{epoch}` at the epoch it read. A stale epoch is refused (unit: `accepting_needs_the_verified_epoch`) | unit; contract; requirement-written (blocked) | #83 |
| 12 | Network interruption preserves safe ownership | `api_mock.rs::a_dropped_connection_never_hands_over_control`: the holder's last stream drops, giving `disconnected`, no holder and private mode held. The agent can't act and the app can't assign or pause. `stream_tickets_are_bounded_and_single_use`: an unopened ticket doesn't mask a disconnect. Viewer through a relay that cuts every connection and refuses new ones for a while: `viewer.rs::a_dropped_connection_leaves_control_with_nobody_until_the_person_resumes` (the viewer reconnects but does not resume; the person does). Unit: `a_person_disconnecting_never_hands_control_to_the_agent` | unit; contract | a browser variant, plus a TCP-level fault that stalls rather than closes: planned |
| 13 | Cancellation prevents subsequent agent operations | `api_mock.rs::cancellation_and_revocation_stop_the_agent` (pause, then every agent call is refused; token revocation). `browser.rs::cancellation_stops_typing_between_keystrokes`: a pause during a 3000-character `type` stops it between keystrokes, with exact `steps_done` matching the page | contract; requirement-written (blocked) | #83 |
| 14 | Stale commands cannot regain control | epoch fencing: `stale_epoch` before `not_controller`; idempotent replays never re-execute (`consequential_requests_are_idempotent`); after a restart, old tokens are refused and old epochs are stale (`a_runtime_restart_resumes_nothing_and_restore_brings_the_session_back`). Unit: `epochs_only_increase`, `a_restart_turns_running_requests_into_unknown_outcomes_for_good` | unit; contract; requirement-written (crash, blocked) | #83 |
| 15 | Sessions cannot access one another's data | `api_mock.rs::sessions_are_invisible_across_tenants` (another tenant's session is `not_found`); `browser.rs::sessions_do_not_share_browser_data` (cookie and localStorage set in one, absent in the other; disjoint process groups; 0700 profiles) | contract; requirement-written (blocked) | #83. Network-level isolation: R-03 |
| 16 | Browser crashes are detected and handled safely | `browser.rs::a_browser_crash_is_detected_and_handled`: SIGKILL of the session's process-group leader; the runtime restarts the engine (`restarts == 1`) in a new process group, control is `paused` with a higher epoch, the pre-crash epoch is stale, the old group is gone, and nothing is reloaded. Restart limit (3 in 300 s, then `failed`): implemented. The mock has a crash hook | requirement-written (blocked) | #83; a crash-loop test reaching `failed` (planned) |
| 17 | Suspension and restoration are demonstrated | `browser.rs::suspension_and_restoration_keep_the_session`: freeze and thaw; hibernate (no processes) and resume with cookie and storage kept; runtime restart, then `restore_session` with storage kept and control paused. Mock: restart and restore (`a_runtime_restart_…`); suspension on the mock returns `unsupported_capability` | contract; requirement-written (blocked) | #83 |
| 18 | Deletion follows documented retention behavior | `api_mock.rs::deletion_removes_the_session_and_its_data`; `api_mock.rs::interrupted_deletions_and_creations_are_finished_at_start` (a deletion cut short by a crash is finished at the next start, never undone; mutation-checked); `browser.rs::deletion_removes_the_browser_and_its_profile` (process group gone, directory gone). Audit retention: `audit.rs::retention_drops_only_dated_records_past_the_cutoff`. Documented: `security-model.md` § Persistence | unit; contract; requirement-written (blocked) | #83 |
| 19 | Resources are measured under representative workloads | `bench.rs::resource_profile` (engine-neutral): 1, 2, 4 and 8 concurrent sessions, each navigating, typing, reading back and streaming at 10 fps. It records start latency, op latencies, frames per second, and per-session PSS, RSS and CPU from `/proc` over the session's process group. `browser.rs::resources_are_measured_per_session` checks the figures against the group. **No measurement exists** | requirement-written (blocked) | #83; then results go to `benchmarks/` |
| 20 | Existing macOS desktop functionality remains operational | The desktop crates are untouched except two things: `syndeo-net`'s classifier moved to `syndeo-reach` (byte-identical, re-exported) and four patch-level dependency updates; the lock file differs from `83e1814` in nothing else (`engineering-log.md`). `cargo test --workspace --locked` on this Mac: see `engineering-log.md` | unit (workspace tests on the macOS host) | CI `ci.yml` (macOS runner) on the draft PR; the release-style journey is not rerun |
| 21 | Unsupported capabilities return explicit errors | `api_mock.rs::unsupported_capabilities_and_versions_are_explicit` (suspension on the mock: `unsupported_capability` naming it; unknown API version: `not_found` with `supported_versions`) | contract | — |
| 22 | External clients use a versioned interface | `/v1/` paths; `Syndeo-Api-Version` on every response; the operations table is the single source and `the_api_document_matches_the_tables` keeps `api.md` in step; unknown request fields are refused (`requests_refuse_unknown_fields`). The Swift and Java clients carry the same table, generated and checked by `the_swift_client_carries_the_tables` and `the_java_client_carries_the_tables`. `swift_client.rs` and `java_client.rs` run them against the runtime, and fail if any required live test was skipped. The Java SDK's jars are built with the JDK alone (`BuildSdk.java`), and a separate project uses them in a container with no Python (`java_sdk.rs`). `java-mutants.py` runs nine mutants of the Java client on JDK 21 | unit; contract; Swift client integration-tested on macOS, Java client on Linux with JDK 17 and 21 (mock engine). The SDK build, its consumer and the Java mutants are implemented; their first execution is the CI run recorded on #89. The SDK's jars are candidates, not published | iOS, Android and mobile clients; person-facing viewers in Swift and Java; anything about a real browser. Kotlin is not used (dependency policy) |
| 23 | Website restrictions remain enforced across transfers | API-level refusal for agent and human, before and after the transfers (`the_continuous_demonstration`). Page-initiated navigation: the blocked site receives zero requests (`page_initiated_navigation_to_a_blocked_origin_is_stopped`). Proxy unit tests: `deny_wins_and_private_addresses_need_an_operator_exception`, `a_public_name_that_resolves_privately_is_refused` | unit (real sockets); requirement-written (blocked) | #83 |
| 24 | Build and deployment are reproducible | Build: `ci/runtime/reproducible-build.sh`, two builds from two paths, identical SHA-256 required (CI job `reproducible`). Dependencies `--locked`. Deployment: `deployment.md` recipe; there is no browser to pin until an engine is permitted | implemented (build check); planned (deployment image) | CI; a pinned image definition once an engine is chosen |

## Fault and adversarial tests the directive lists

| Fault | Test | Level |
|---|---|---|
| Agent tries to observe or act during private mode | the continuous demonstration / mock flow: every observation path | contract; requirement-written (blocked) |
| Stale epoch after takeover | `stale_epoch` assertions | contract; requirement-written (blocked) |
| Revoked token mid-operation | `cancellation_and_revocation_stop_the_agent` | contract |
| Cancellation mid-input | `cancellation_stops_typing_between_keystrokes` | requirement-written (blocked) |
| Duplicate or replayed request; key reuse with another body | `consequential_requests_are_idempotent` | contract |
| Storage fault while recording state (write, flush, rename, directory flush), with restarts | `persistence_faults.rs` (test build with `fault-injection`): an admission that cannot be recorded never reaches the engine; an unrecorded result is `outcome_unknown` and never runs again; grants are refused and takeovers apply; a creation that cannot be recorded never appears; after a restart, an admission that may be on disk is unknown. Each rule was mutation-checked (7 mutants, all caught) | contract (mock; injected faults, not real disk failure) |
| Crash during an operation | `a_restart_turns_running_requests_into_unknown_outcomes_for_good` (unit); runtime restart (contract); engine kill (requirement-written, blocked) | unit; contract; requirement-written (blocked) |
| Connection drop of the holder | `a_dropped_connection_never_hands_over_control` | contract |
| Cross-tenant access | `sessions_are_invisible_across_tenants` | contract |
| SSRF and DNS rebinding to private addresses | `a_public_name_that_resolves_privately_is_refused` | unit (real sockets) |
| Covered or hidden element click | `a_covered_element_is_not_clicked` | requirement-written (blocked) |
| Stale element reference after navigation | `element_refs_round_trip_and_go_stale_with_their_document` | unit |
| Oversized messages and bodies | `an_oversized_request_body_is_refused`: a body over the 16 MiB API cap is `invalid_request` and nothing is created | contract |
| Stream exhaustion | `stream_tickets_are_bounded_and_single_use` | contract |
| Racing creations past the session limit or a tenant's quota | `limits.rs::racing_creations_never_pass_the_session_limit`, `racing_creations_never_pass_a_tenant_quota` | contract |
| One tenant taking every session | `limits.rs::a_tenant_at_its_quota_is_refused_and_another_is_not` (default share; an operator's quota wins; lowering one closes nothing) | contract |
| Connection exhaustion; a request head or body sent slowly | `limits.rs::a_connection_beyond_the_limit_is_closed_and_a_freed_place_is_reused`, `a_request_head_left_unfinished_is_closed_at_the_header_timeout`, `a_body_that_stops_is_cut_off_and_one_that_keeps_coming_is_read` | contract |
| One credential flooding the runtime | `limits.rs::a_credential_holds_no_more_requests_than_it_may_and_others_go_on`, `a_credential_sending_too_fast_is_told_when_to_retry`; `throttle.rs` units | contract (limits provisional) |
| A session's browser opening unbounded connections | `egress.rs::the_proxy_holds_no_more_connections_than_its_limit` | unit (real sockets); with a browser: requirement-written (blocked) |
| One session's browser using another session's egress proxy | `netns.rs::a_process_in_a_session_namespace_reaches_its_own_proxy_and_nothing_else`, with `--network-isolation namespace`: another session's proxy is refused. With `none`, a gap (security-model T11a) | integration (Linux CI, probe process); with an engine: blocked |
| An engine process bypassing the proxy | the same test: from inside a session's namespace, the host's loopback is refused and a network address unreachable, and only loopback exists; `netns.rs::the_runtime_makes_a_namespace_per_session_when_told_to` runs the runtime with it | integration (Linux CI, probe process); with an engine: blocked |
