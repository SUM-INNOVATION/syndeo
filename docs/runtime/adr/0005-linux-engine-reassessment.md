# ADR 0005: the Linux engine, reassessed

**Status: open. No engine is permitted. No assessed engine has a
maintained configuration that meets the dependency policy. The decision
belongs to the project owner.**

Dates: 2026-12-13, revised 2026-12-14. Replaces ADR 0001 (withdrawn).

## Context

ADR 0001 chose Chromium. The project then excluded Chromium, Chrome, Chrome
for Testing and CEF, and anything that downloads them indirectly, and
removed that backend before it ran. Engines are now chosen under
[`docs/dependency-policy.md`](../../dependency-policy.md), which covers:
- engines and libraries, including their bundled and imported sources;
- tools, services, fonts and transitive dependencies.

**The owner's decisions of 2026-12-14:**
- No exception is authorized for components controlled by Google.
- WPE WebKit and WebKitGTK, as assessed, are therefore not permitted.
  Turning off optional graphics or media features does not help, because
  upstream requires WebP.
- No major engine fork is to be started, and no sandbox may be weakened.

A backend has to meet three sets of requirements:
- ADR 0004's isolation rules: a process group per session, a control
  channel no tenant can reach, a sandbox verified from `/proc`, all traffic
  through the session's egress proxy, and no calls to the engine's vendor;
- the "a real backend must provide" column of `capability-matrix.md`;
- the dependency policy.

**How this was assessed.**
- **Sources only.** Nothing was installed, built or run. The facts come from
  upstream sources and build files at the immutable refs below, release
  data, and distribution metadata, observed on 2026-12-14.
- **Paths.** A path with a line number is at that ref.
- **Leads.** Code-search results on upstream default branches were used
  only to find leads. Each lead was confirmed in the tree at the ref.
- **Not exhaustive.** A component not listed here has not been cleared.

| Engine | Ref | Commit |
|---|---|---|
| WPE WebKit | tag `wpewebkit-2.54.4` | `eee64692bb843ec1a87d4a2f4b1dd5539a97a054` |
| WebKitGTK | tag `webkitgtk-2.54.4` | `9b6e0c31940db29942cba5889f6ec84a1b3360cc` |
| Gecko (Firefox ESR) | tag `FIREFOX_153_9_0esr_RELEASE` | `ddb95fa1bb32e33d7ed8c6b615d83b0fb18eadd1` |
| Gecko (Firefox release, spot checks) | tag `FIREFOX_162_0_RELEASE` | `e1faf9f52600559fe0ac1366c4f05c58cf746cd7` |
| Ladybird | `master` (no release suited to this) | `7ccae80eff06fb6b5436b554e553265f6ffa2907` |
| Servo | crate `servo` 0.5.0 | crates.io checksum `331e15df72165ca15b3945970c6870c4b7367be116ded058fda4f41190b265b8` |

WebKit 2.54.5 was tagged on the day of this assessment. It was not
assessed.

## How components are classified

As the dependency policy defines them:
- **(a) the vendor's own project**, vendored or linked;
- **(b) the vendor's code imported into the engine's own tree**: extracted,
  ported or forked;
- **(c) an independent project** with vendor contributors or members;
- **ambiguous**, with the reason given, for the owner to decide.

(a) and (b) fall under the policy whatever they are renamed or wrapped as.
(c) is not excluded by that fact alone.

## The candidates against the policy

### WPE WebKit and WebKitGTK 2.54.4

Both ports build from the same tree. The cited line numbers hold at both
tags.

| Component | Evidence | Class | Removable by a build option? |
|---|---|---|---|
| libwebp | `find_package(WebP REQUIRED COMPONENTS demux)`: `Source/cmake/OptionsWPE.cmake:25`, `OptionsGTK.cmake:28` | (a) | **no** |
| Skia | `USE_SKIA` defaults on (`OptionsWPE.cmake:155`, `OptionsGTK.cmake:162`), and Cairo is set off (`OptionsWPE.cmake:442`, `OptionsGTK.cmake:307`), so Skia is the only 2D backend | (a) | **no** working alternative |
| ANGLE | `USE_ANGLE` follows `ENABLE_WEBGL` (`OptionsWPE.cmake:445`, `OptionsGTK.cmake:310`) | (a) | yes: WebGL off |
| WOFF2, JPEG XL, AVIF (with their libraries) | on by default (`OptionsWPE.cmake:59-62`, `OptionsGTK.cmake:112-115`) | (a) | yes, each losing that format |
| Bundled third-party code | `Source/ThirdParty` holds ANGLE, Skia, libwebrtc, googletest and others (identical tree at both tags) | (a) | partly |

The network process is not sandboxed. Upstream treats it as trusted
(`Source/WebKit/UIProcess/Launcher/glib/BubblewrapLauncher.cpp:795-799`).

**Result: not permitted.** The WebP requirement and Skia alone exclude it.

### Gecko (Firefox ESR 153.9)

**Compiled into a Linux build, with no build option to remove it:**

| Component | Evidence | Class | What it does |
|---|---|---|---|
| Skia | unconditional in `gfx/moz.build:29`. Cairo can be chosen by preference for canvas and content on GTK, but Skia is still required at platform start-up and in WebRender's blob rasterizer | (a) | 2D graphics |
| ANGLE's shader translator | `gfx/angle/moz.yaml` (`chromium.googlesource.com/angle/angle`); built on every platform | (a) | WebGL; only a run-time preference turns WebGL off |
| libwebp | `config/external/moz.build:51-52`. `--with-system-webp` only swaps in the system copy of the same library | (a) | WebP |
| brotli, woff2 | `config/external/moz.build:32-33`, unconditional | (a) | `br` encoding, WOFF2 fonts |
| libvpx, libyuv, abseil-cpp, protobuf, double-conversion, snappy, the content-analysis SDK, Lit; Rust crates `flatbuffers` (through the mandatory `adblock` crate) and `zerocopy` (through the build's workspace-hack crate) | their `moz.yaml` or README origins; built unconditionally | (a) | video, colour conversion, storage compression, number formatting, front-end widgets and more |
| irregexp | `js/src/irregexp/moz.yaml`: V8, revision `199031eb…` | (b) | the JavaScript RegExp engine |
| Chromium IPC | `ipc/chromium` (`ipc/moz.build`) | (b) | all multi-process IPC |
| The Linux sandbox's seccomp layer | `security/sandbox/chromium/moz.yaml`: `chromium/src`, revision `80712e7b…`. It is compiled into the Linux sandbox (`security/sandbox/linux/moz.build`), and the tree has no other seccomp implementation | (b) | the content and socket process sandbox |
| Other imported Chromium and Blink code | `gfx/ycbcr`, `media/libmkv`, the Widevine CDM API headers, Web Audio DSP, `Decimal`, the Safe Browsing protocol definitions, profiler and `Dafsa` code | (b) | rendering, media, forms, profiling |
| zstd; React and Redux (in DevTools) | `third_party/zstd` (Meta), DevTools' vendored React | (a), Meta | content decoding; the DevTools UI. Meta's components need an explicit exception, and none is granted |

**Removable by build options:**

| Option | Removes | Loses |
|---|---|---|
| `--disable-webrtc` | Google's WebRTC, as Mozilla's fork | `RTCPeerConnection`, and real camera, microphone and screen capture |
| `--disable-crashreporter` | Breakpad | crash reports |
| `--disable-updater` or `--disable-zucchini` | zucchini | the updater's patches |
| `--disable-eme` | the Widevine download and preferences (not the headers) | DRM playback |
| `--disable-jxl` | the JPEG XL crates (ambiguous) | nothing on ESR, where JPEG XL is off |

**Vendor services, controlled by preferences:**
- Google Safe Browsing. It is inert in a build without a Google API key.
- Google geolocation.
- The Widevine download.
- Google as the default search engine.

Each has a preference that turns it off. Mozilla's own services (Normandy,
captive-portal and connectivity checks) are separate preferences.

**Ambiguous, for the owner:**
- libaom: from a multi-vendor alliance, hosted on Google's source host.
- OTS: an independent upstream of Chromium-origin code.
- jxl-rs: Google-employee authors.
- CLD2: Google-authored.
- The HSTS preload list, the Certificate Transparency log list and the
  WebExtension schemas: data imported from Chromium, not code.

**Independent (c):** HarfBuzz, ICU, libjpeg-turbo, FreeType, dav1d,
FFmpeg (`ffvpx`), Opus, LLVM.

**Fit, where it matters to ADR 0004:**
- **What it has:**
  - Headless mode, and WebDriver BiDi with screenshots and sandboxed script
    realms.
  - Per-context proxy settings, Fission (site isolation, on by default),
    and a seccomp sandbox at level 6.
- **Where it clashes with ADR 0004:**
  - BiDi listens on a local TCP port, and no pipe transport was found.
    ADR 0004 allows no port for the control channel.
  - Without user namespaces, the sandbox stops at seccomp plus a broker.
- **Unverified:**
  - whether synthesized input is `isTrusted`;
  - whether there is a live frame stream (BiDi has none);
  - whether the accessibility tree is readable headless.
- **Maintenance:**
  - ESR dot releases every two weeks, and ESR 153's projected end of life
    is 2027-09-21.
  - Debian ships 153.9.0esr with security support.
  - Ubuntu 24.04 ships Firefox only as a snap.

**Result: not permitted, and no configuration of it would be.** A build
with every removable item removed still contains every component in the
first table. Passing the policy would mean replacing:
- its 2D graphics;
- its RegExp engine;
- its IPC;
- its sandbox's seccomp layer;
- its WebP, VP8/VP9, brotli, WOFF2, storage-compression and WebGL support.

That is a major engine fork, which the owner has excluded.

### Ladybird (`7ccae80e`)

Ladybird is maintained, with frequent release tags.
- **What its manifest requires** (`vcpkg.json`):
  - Skia, on every platform;
  - ANGLE, on Linux;
  - libwebp, libyuv and brotli;
  - FFmpeg with libvpx.
- **What is not Google's:** its WOFF2 decoder is its own implementation.

**Result: not permitted.**

### Servo 0.5.0

Mandatory dependencies:
- `mozangle` (ANGLE);
- `skrifa`, `read-fonts` and `font-types` (Google Fonts' fontations);
- `brotli`.

Its embedding in `syndeo-servo` is also documented as unsafe for untrusted
sites (README, "A page, rendered").

**Result: not permitted.**

## Does a maintained, compliant configuration exist?

**No, for any engine assessed.** Each one compiles components the policy
excludes in its core: 2D graphics and image formats, and in Gecko also its
RegExp engine, IPC and sandbox. No build option removes them.

| Engine | Best option-only build loses | Still excluded after that |
|---|---|---|
| WPE WebKit / WebKitGTK | WebGL, JPEG XL, AVIF, WOFF2 | libwebp, Skia |
| Gecko ESR | WebRTC and media capture, crash reports, the updater, DRM | the first Gecko table |
| Ladybird | not assessed: no options for these | Skia, ANGLE, libwebp, libyuv, brotli |
| Servo 0.5 | not assessed | ANGLE, fontations, brotli |

## Options

1. **No Linux browser for now** (in force). The runtime keeps:
   - its engine-neutral core;
   - its contract on the mock;
   - its blocked browser requirements.

   SDK, authorization and isolation work continues. Nothing that needs a
   browser is claimed.
2. **The owner changes a constraint.** The candidates closest to running
   are:
   - WPE WebKit: for its headless platform, public input injection, live
     frames and isolated worlds;
   - Gecko ESR: for its maintenance and Debian security support, though it
     clashes with ADR 0004 on the control channel.

   Either needs the owner to admit named components. This ADR makes no
   recommendation on the policy itself.
3. **Watch the field.** Reassess at each Gecko ESR, each WebKit stable
   series, and Ladybird's and Servo's releases, against the same tables.
   No candidate today is close to removing the components above.

## Decision

None. Option 1 stands until the owner decides otherwise. The real-browser
requirements in `tests/browser.rs` and `tests/bench.rs` stay as they are,
blocked, and mock results never count as browser results.

## Consequences

- Ledger rows that need a browser stay *requirement-written (blocked)*. So
  does resource measurement.
- The human viewer was blocked here too. On 2026-12-14 the owner directed
  that its own behaviour be built against an explicitly labelled synthetic
  frame source (`viewer.md`). With a browser, it stays blocked.
- `--engine` accepts only `mock`. A new engine is added behind the `Engine`
  interface; the API and the client don't change.
- When an engine is chosen, these apply to it unchanged:
  - ADR 0004's isolation rules;
  - the sandbox verification in `procs.rs`;
  - the egress proxy.
- The estimates in `roadmap.md` start from a permitted engine. While none
  exists, they do not start.
