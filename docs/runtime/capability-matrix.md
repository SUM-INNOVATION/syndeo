# Capability matrix

What each engine can do, and how far that has been verified. The
capability names are the API's own (`syndeo-runtime-core::ops::Capability`,
returned by `get_supported_capabilities`). Asking for a capability an
engine does not declare returns `unsupported_capability` naming it. That is
ledger 21, contract-tested in `unsupported_capabilities_and_versions_are_explicit`.

## Status words

- **implemented**: the code exists and compiles.
- **contract-tested**: run against the mock engine through the external API.
- **browser-tested**: run against a real browser. *Nothing in this matrix
  is, and nothing can be yet: no browser backend is permitted (ADR 0005).
  The Chromium backend that existed earlier on 2026-12-13 was removed, and
  had never run.*

## Matrix

The middle column is what any real backend must provide for the capability.
ADR 0005 records what each candidate engine offers against it.

| Capability | Operations it gates | Mock | A real backend must provide | Desktop Syndeo.app (WKWebView, for reference) |
|---|---|---|---|---|
| PersistentProfiles | `create_session{profile: persistent}` | contract-tested | a profile directory per session, nothing shared (ADR 0004) | one shared default data store; no per-session profiles |
| Suspension | `suspend_session`, `resume_session` | **not declared** → `unsupported_capability` (contract-tested) | freeze: `SIGSTOP`/`SIGCONT` of the session's process group (runtime side, `procs.rs`); hibernate: stop the engine, keep the profile | none |
| Restore | `restore_session` | contract-tested | relaunch with the same profile; control comes back paused (runtime side) | tabs restored from `session.txt` |
| Tabs | `list_tabs`, `create_tab`, `switch_tab`, `close_tab` | contract-tested (single tab) | several pages per session, and popups attributed to their opener | yes, through the desktop control socket |
| AccessibilityTree | `get_accessibility_tree` | **not declared** | the engine's accessibility tree, readable with no display | no |
| DocumentStructure | `get_document_structure` | contract-tested | script evaluation in a world isolated from the page's scripts | page text through the control socket |
| CaptureView | `capture_view` | contract-tested | a screenshot of the rendered view, with no display | one-shot PNG snapshot |
| Streaming | `start_stream`, `stop_stream`, stream events | contract-tested | frames of the rendered view as they change, with flow control, with no display | none |
| PointerInput | `click`, `send_pointer_input` | contract-tested | trusted (not script-synthesized) pointer events; a hit test so a covered element is not clicked | clicks through the control socket |
| KeyboardInput | `type`, `send_keyboard_input` | contract-tested | trusted key events, one character at a time, so typing can be fenced between characters | yes |
| TouchInput | `send_touch_input` | **not declared** | trusted touch events | no |
| ImeComposition | `send_keyboard_input{compose}` | **not declared** | IME composition events | no |
| FileUpload | `upload_file` | **not declared** | setting a file input's files from a staged file (session `uploads/`, 10 MiB cap) | downloads only |
| FieldReadback | `read_field`, `verify_field`, `inspect_fields` | contract-tested | property reads in the isolated world; passwords reported as `Redacted{length}` (runtime side) | no |
| PrivateMode | `enter_private_mode`, `exit_private_mode`, `allow_agent_observation` | contract-tested | nothing: enforced by the runtime, not the engine | none: the Stop button hands tabs to the person, without a privacy state |
| ResourceAccounting | `get_resource_usage` per-session figures | **not declared**: usage is still listed per session, with zero figures, since the mock runs no processes | a process group per session; figures come from `/proc` (runtime side, `procs.rs`) | none |

## Engines

| Engine | State | Where |
|---|---|---|
| Mock | implemented, contract-tested; **not a browser** | `crates/syndeo-runtime/src/mock.rs` |
| Chromium | **removed** 2026-12-13 (architecture constraint); never ran | ADR 0001 (withdrawn) |
| WebKitGTK, WPE WebKit 2.54.4 | **not permitted**: upstream requires WebP, and Skia is the only 2D backend | ADR 0005 |
| Gecko (Firefox ESR 153.9) | **not permitted**: Google components and imported Chromium/V8 code in core subsystems, none removable by a build option | ADR 0005 |
| Ladybird | **not permitted**: requires Skia, ANGLE, libwebp and more | ADR 0005 |
| Servo 0.5 (`syndeo-servo`) | **not permitted**: requires ANGLE, fontations and brotli; the existing embedding is also documented unsafe for untrusted sites | ADR 0005 |
