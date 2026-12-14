# ADR 0005: the Linux engine, reassessed

**Status: open. No engine is permitted. The decision belongs to the project
owner.**

Date: 2026-12-13. Replaces ADR 0001 (withdrawn).

## Context

ADR 0001 chose Chromium. The project then excluded Chromium, Chrome, Chrome
for Testing and CEF, and anything that downloads them indirectly. The
backend was removed before it ran. The project also adopted a dependency
policy that covers engines, libraries, build and test tools, services,
fonts and transitive dependencies.

A backend has to meet three sets of requirements:
- ADR 0004's isolation rules: a process group per session, a control
  channel no tenant can reach, a sandbox verified from `/proc`, all traffic
  through the session's egress proxy, and no calls to the engine's vendor.
- The "a real backend must provide" column of `capability-matrix.md`.
- The dependency policy.

This ADR assesses the three candidates against all three. **Nothing was
installed, built or run for it.** The facts come from upstream source, build
files, release notes, API references and distribution package metadata, as
of 2026-12-13. Each row says where a fact comes from. The decisive facts were
checked against WebKit's `main` branch: the build options and the sandbox
launcher.

## Candidates

- **WPE WebKit 2.54** (WPE 2.0 API, WPEPlatform).
- **WebKitGTK 2.54** (`webkitgtk-6.0`). Both are WebKit's GLib ports,
  maintained by Igalia. They share most code, including the sandbox and the
  network layer.
- **Servo**, as embedded by the existing `syndeo-servo` (Servo 0.5, the
  off-by-default `renderer` feature).

## Requirements

| Requirement | WPE WebKit | WebKitGTK | Servo (`syndeo-servo`) |
|---|---|---|---|
| Runs with no display | yes: WPEPlatform's headless backend, on by default. It needs a DRM device, or EGL with `EGL_MESA_platform_surfaceless`, and has no shared-memory path; Mesa's software renderer should do, but that is untested | no native headless mode. Upstream's testing docs use Xvfb or weston's headless backend | software rendering through `vello_cpu`; the existing binary opens a window (`winit`) |
| Capture of the rendered view | snapshots (`webkit_web_view_get_snapshot`); live frames from a custom `WPEView` (`render_buffer`, `buffer-rendered`, `wpe_buffer_import_to_pixels`) | snapshots only (a `GdkTexture`); live frames would mean capturing the compositor | not built in `syndeo-servo` |
| Trusted input, injected | public API: `wpe_view_event()` with pointer, scroll, keyboard and touch events, plus a subclassable input-method context. *Not verified:* that every injected path is seen as `isTrusted` | no public injection API; WebDriver synthesizes mouse and keys inside the UI process, and has no touch | through the embedding API |
| Script in a world isolated from the page | yes: `evaluate_javascript` with a `WebKitScriptWorld` name (2.40+) | yes, same API | no isolated worlds in the embedding |
| Accessibility tree, read with no display | exposed over AT-SPI (D-Bus) only. A reader needs an AT-SPI bus; WebKit has no API that returns the tree | same | partial; no tree reader built |
| Sandbox | always on in the 2.0/6.0 APIs. Bubblewrap with user namespaces and a seccomp denylist. The only switch is `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1`, which Syndeo will never set. No fallback without user namespaces; Ubuntu 24.04's AppArmor restriction applies | same | none in `syndeo-servo`, which is single-process. Servo's own multiprocess mode is experimental |
| **Network process** | **not sandboxed**: upstream "for now" considers it trusted (`BubblewrapLauncher.cpp`). It is also shared by all sessions in one UI process | same | Syndeo's own network process handles loads |
| Per-session profile and proxy | `WebKitNetworkSession`: persistent or ephemeral, proxy settings per session | same | through Syndeo's network process |
| Site isolation | not shipped | not shipped | no |
| Correct web semantics | mature engine | mature engine | **documented unsafe for untrusted sites**: no cross-origin read enforcement, empty form POST bodies, unbounded response buffering (README, "A page, rendered") |
| Automation channel | WebDriver (`WebKitWebDriver`); the inspector protocol is undocumented as a stable interface and has no input domain. The runtime would drive the API directly, not either channel | same | embedding API |
| Rust bindings | `wpe-webkit` and `wpe-platform` 2.54.3, first published 2026-11-27, one maintainer | `webkit6` 0.6.1, GNOME's Rust bindings | native Rust |
| Resource use | **unmeasured**; no official per-view figure exists | unmeasured | unmeasured |

ADR 0004's process-group rule can still hold for WebKit. The runtime would
start **one engine host per session**, so each session gets its own UI
process, network process and web processes. That gives one process group,
and it keeps one session's network process from serving another. The
unsandboxed network process would then need confinement from outside: the
runtime's own namespace, Landlock and seccomp setup for the host, before
WebKit's bubblewrap runs inside it. That design is untested.

## Maintenance and distribution

| | WPE WebKit | WebKitGTK |
|---|---|---|
| Current stable | 2.54.4 | 2.54.4 (2 Dec 2026) |
| Cadence | a stable series every March and September; point releases in between | same |
| Advisories | WebKitGTK/WPE advisories, most recently WSA-2026-0007 (18 Nov 2026, 26 CVEs, fixed in 2.54.3) | same |
| Ubuntu 24.04 / 26.04 | **not packaged**; the last Ubuntu packages are jammy and focal | packaged, 2.52.6, with security notices through USN-8703-1 (31 Aug 2026) |
| Debian 13 (trixie) | 2.48.3, **marked as receiving no security updates** | 2.54.3, with security updates (DSA-6647-1) |

Either WebKit port would be **built from source by the project**, pinned and
rebuilt for each security release. WPE has no maintained distribution
package for the hosts the CI uses. Building from source also controls which
optional libraries are linked; see the next section.

## What each candidate brings with it

Every item below was assessed against the project's dependency policy. The
policy itself is not published in this repository; the project owner holds
the full assessment.

### WebKit (both ports)

| Component | How it arrives | Can it be left out? |
|---|---|---|
| Skia (2D rendering) | bundled in the release tarball; `USE_SKIA` is forced on, and Cairo was removed as an alternative in 2.54 | **no**, in any supported release |
| libwebp | `find_package(WebP REQUIRED)`; Skia's encoders link it too | **no** build option; only a source patch |
| ANGLE (WebGL) | bundled; built when `ENABLE_WEBGL` is on (the default) | yes: `-DENABLE_WEBGL=OFF`, losing WebGL. The source stays in the tarball |
| googletest | bundled | not built in release builds |
| libjxl, with Highway | system library, `USE_JPEGXL` | yes: `USE_JPEGXL=OFF`, losing JPEG XL |
| libavif, with libaom, libgav1, libyuv | system library, `USE_AVIF` | yes: `USE_AVIF=OFF`, losing AVIF |
| woff2 | system library, `USE_WOFF2` | yes, but WOFF2 fonts then need FreeType built with Brotli |
| Brotli | FreeType and libsoup link it in the distribution builds | only by building FreeType and libsoup without it, which loses WOFF2 and `br` decoding. *Not verified* |
| libvpx | GStreamer's plugin packaging | by not installing those plugins |
| libwebrtc | not in the tarballs; WebRTC is off in release builds and uses GStreamer when on | not present |
| pdf.js, xdgmime | bundled | pdf.js: `ENABLE_PDFJS=OFF` |
| Licences | WebKit: portions LGPL, portions BSD; Skia BSD-3-Clause; ANGLE BSD-3-style; pdf.js Apache-2.0 | |

### Servo 0.5 (`syndeo-servo`, `renderer` feature)

| Component | How it arrives |
|---|---|
| `skrifa`, `read-fonts`, `font-types` (font parsing) | Servo's font stack, and `vello_cpu` |
| `mozangle` (ANGLE packaged for Rust) | WebGL |
| `brotli`, `brotli-decompressor` | content decoding |
| `aws-lc-rs` | rustls' default provider, switched on by Servo's features |

Whether Servo can be built without these was not checked.

**Result.** As released, neither WebKit port passes the dependency policy.
Each requires a component the policy excludes and that no build option
removes. Servo 0.5 also brings excluded components, on top of its documented
defects. Building WebKit with WebGL, JPEG XL and AVIF off narrows the gap,
but does not close it.

## Options

1. **WPE WebKit, if the owner admits named components under the policy.**
   - It is the only candidate with all of these built in: a headless
     platform, public trusted-input injection, live frame capture, isolated
     worlds and an always-on sandbox. It is also maintained on a regular
     schedule.
   - The project would build it from source with WebGL, JPEG XL and AVIF
     off, and record each remaining excluded component as an exception.
   - The remaining engineering: the per-session engine host, confining the
     network process from outside, an AT-SPI reader, and a first run on
     authorized Linux infrastructure.
2. **WebKitGTK on the same terms.** It is weaker than WPE here: it has no
   headless mode, no public input injection and no live frames. Its only
   advantage is an Ubuntu package, and the project would build its own
   anyway to control linked libraries.
3. **Servo.** Fix the three documented defects in Syndeo's network path,
   adopt a process sandbox, add isolated worlds and capture, and replace or
   admit its excluded components. This is a multi-quarter effort with
   web-compatibility risk that can't be estimated before it starts. It is
   **not** a shortcut. The existing embedding stays unsafe for untrusted
   sites and stays out of production.
4. **No Linux browser for now.** The runtime keeps its engine-neutral core,
   its contract on the mock, and its blocked browser requirements. Nothing
   browser-dependent is claimed.

Gecko (Firefox) was not assessed. It was outside the requested scope, and
its own bundled components would need the same review.

## Decision

None yet. A recommendation, for the owner to accept or reject:
- If the owner will admit specific components, choose **option 1**, because
  it reaches a first browser run soonest.
- Otherwise, choose **option 4**, and treat Servo as long-term research,
  not as the runtime's engine.

Either way, the real-browser requirements in `tests/browser.rs` and
`tests/bench.rs` stay as they are. Mock results never count as browser
results.

## Consequences

- Ledger rows that need a browser stay *requirement-written (blocked)*.
- `--engine` accepts only `mock`. A new engine is added behind the `Engine`
  interface; the API and the client don't change.
- When an engine is chosen, ADR 0004's isolation rules, the sandbox
  verification in `procs.rs`, and the egress proxy apply to it unchanged.
