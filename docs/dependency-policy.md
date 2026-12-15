# Dependency policy

This policy covers what Syndeo builds from, ships, runs and contacts:
- browser engines, libraries and their bundled sources;
- build and test tools, and SDKs;
- hosted services, telemetry, DNS defaults, fonts and CDNs;
- transitive dependencies, at every level.

**Syndeo does not conform to it yet.** The open items below are recorded
until they are removed. No release, document or report may describe Syndeo
as conforming while any open item remains, and a claim needs an inventory
that supports it.

## The rule

- **Google.** No component controlled by Google is used.
- **Microsoft and Meta.** No component controlled by Microsoft or Meta is
  used without an exception that is explicit, recorded here, and as narrow
  as the use.
- **No indirect routes.** A component is not admitted because it arrives
  indirectly. That includes a wrapper or a rename, a download at build or
  run time, a package that fetches it, and a dependency of a dependency.
- **Existing dependencies** are audited too, not only new ones.

## Deciding what is vendor-controlled

| Kind | Example | Treated as |
|---|---|---|
| A vendor's own project: it owns the repository, the releases or the trademark | a vendor's library or service | the vendor's |
| A vendor's code imported into another project: vendored sources, a port, a fork, or a translation that keeps the original's structure | a crate that compiles a vendor's C sources | the vendor's, whatever the containing project's name |
| An independent project that vendor employees contribute to, or that a foundation funded partly by vendors governs | a language toolchain | not the vendor's by that fact alone; recorded and reviewed |
| An independent implementation of a public format or protocol | a decoder written from a published specification | not the vendor's by that fact alone, even if the format originated there |

When a case is ambiguous, it is recorded as ambiguous and decided by the
project owner. It is not settled by assuming it is allowed.

## Recording a finding

Each finding records:
- the component;
- its vendor, and the kind of control (table above);
- its purpose;
- the dependency path that brings it in, per target;
- a replacement, if there is one;
- its status: present, optional (off by default and not shipped), lock-only
  (in `Cargo.lock` but compiled for no supported target), removed, or
  excepted.

A metadata match (a repository or an author) is a lead, and is checked by
hand. A dependency that matches nothing is not thereby cleared. Funding and
maintainer affiliation, and C sources bundled in crates that were not
inspected, are outside what has been audited so far.

## Exceptions

| Exception | Scope | Not covered |
|---|---|---|
| GitHub and GitHub Actions (Microsoft) | the existing use: repository hosting, issues, pull requests and releases; CI and release builds on GitHub-hosted runners; the `actions/*` steps the workflows use | any other Microsoft product or service. Software preinstalled on runner images is not used, and a test that needs a browser does not use the images' browsers |

## Open items

Status as of 2026-12-14. Where a decision is pending, the item stays open.

| Component | Vendor and kind | Used for | Where | Replacement | Status |
|---|---|---|---|---|---|
| `zstd-sys` (bundles the zstd C library) | Meta's code, imported | compressing cached response bodies | `syndeo-cache`, and every crate above it | an independent implementation of the same format (RFC 8878), read-compatible with existing caches; proposed in #90 | present; recorded until removed |
| `zerocopy`, `zerocopy-derive` | Google's project | byte casts inside `rand` 0.8's ChaCha backend, and `ahash` | desktop and CLI crates through `rand` 0.8, `libp2p-core` and `ahash` | `getrandom` directly where `rand` is only used for OS randomness; upstream changes elsewhere | removed from the runtime crates; present in desktop and CLI crates |
| `skrifa`, `read-fonts`, `font-types` | Google's projects | font parsing in the desktop UI toolkit | `syndeo-ui` through `egui`/`epaint` | a different text stack, or a different toolkit | present |
| `simd-adler32` | independent project; its aarch64 NEON code is, in its own words, a "Conversion of the code from Chromium zlib" (Google's) | Adler-32 checksums when PNG images are decoded | `syndeo-ui` through `image`, `png` and `fdeflate`, and `miniz_oxide`'s optional `simd` feature; the NEON code is compiled for Apple silicon, so it ships in the macOS package | `adler2`, which `miniz_oxide` uses without that feature; `fdeflate` requires `simd-adler32`, so an upstream change or a PNG decoder without it | present in `syndeo-ui`; not in the runtime |
| Noto Emoji font | Google's | emoji glyphs bundled into `syndeo-ui` | `eframe`'s `default_fonts` feature | drop the feature; keep the toolkit's other bundled fonts | present |
| Google Public DNS option (`doh:google`) | Google's service | a selectable DNS-over-HTTPS resolver (not the default) | `syndeo-net`, and the `--dns` flags of the CLI tools | remove the option; nothing stores it, and passing it is refused by name | present; removal in draft #93, not merged |
| Google, Bing and Startpage search choices | Google's and Microsoft's services; Startpage sends searches on to Google and Bing | selectable address-bar search in Syndeo.app | `syndeo-app` | remove all three; a saved choice of one reads as Off and is named, so words go to no engine the person did not choose | present; removal in draft #94, not merged |
| DuckDuckGo search choice, the current default | DuckDuckGo's service; by its own help pages its traditional results come largely from Microsoft's Bing and most of its ads through Microsoft's ad network | address-bar search in Syndeo.app | `syndeo-app` | no exception is approved. Draft #94 makes Off the default and keeps DuckDuckGo only as a choice a person makes | present as the default; not cleared; whether to offer it at all is the owner's decision |
| Brave Search choice | Brave's service, with its own index; by default it answers question-like searches with AI from language models it does not name | address-bar search in Syndeo.app | `syndeo-app` | draft #94 keeps it as a choice, not a default | ambiguous: what is behind its default answers cannot be checked |
| A Google STUN server | Google's service | a WebRTC probe in a macOS CI test | `ci/` | the local STUN server the test already starts | present (test tooling); removal in draft #95, not merged |
| Google and YouTube pages as probe targets | Google's services | release verification through the proxy | `ci/verify-release.sh` | other public sites measured to be as strict about HTTP/2 | present (release tooling); removal in draft #95, not merged |
| Instructions that measure with Google Chrome | Google's product | benchmark instructions | `README.md` | instructions without it | present (docs); removal in draft #96, not merged |
| `ring` | independent project containing code sourced from BoringSSL (Google's) | TLS cryptography for rustls; the proxy's certificate authority; QUIC | every networking crate, including the runtime's | no maintained provider is cleared as it stands; the closest, and what each costs, are in `tls-provider-assessment.md` | present; not cleared, no exception; owner decision on the options there |
| `curve25519-dalek`, `ed25519-dalek` | independent project; portions "originally derived from" Go's ed25519 (Google's Go project): the 32-bit field backend, not compiled on 64-bit targets, and the naming of its point models | Ed25519 signing | `syndeo-keystore`; libp2p in `syndeo-peer` | under review | ambiguous; owner decision |
| `aws-lc-rs`, `aws-lc-sys` | Amazon's project derived from BoringSSL (Google's) and OpenSSL | a rustls provider | only with the off-by-default `renderer` feature | goes with that feature | optional; ambiguous |
| `mozangle` | Mozilla's packaging of ANGLE (Google's) | WebGL shader translation in the optional Servo renderer | `syndeo-servo` | none within that engine version | optional |
| `brotli`, `brotli-decompressor` | independent Rust port of Google's reference code | content decoding in the optional Servo renderer | `syndeo-servo` | under review | optional; ambiguous |
| `windows`, `windows-sys` and related crates | Microsoft's projects | Windows API bindings in cross-platform crates | `Cargo.lock` only: compiled for no supported target | none needed while Windows is not a target | lock-only; owner decision |
| Rust toolchain, crates.io, LLVM | independent foundations with vendor members and contributors | compiler and registry | everything | none practical | recorded; no exception assumed |
| WebKit in macOS (`WKWebView`) | Apple's operating-system component, reported to include components that originated at Google (not verified here) | the desktop app's engine | Syndeo.app | none on macOS without another engine | recorded; owner decision |
| Kotlin (language, compiler, standard library) | developed by JetBrains; governed by the Kotlin Foundation, whose founding members are JetBrains and Google. Google holds 2 of its 7 board seats and 1 of the 3 Language Committee seats; Meta is a Gold member with a board seat (kotlinfoundation.org, 2026-12-14) | the planned Kotlin client of the runtime | not added | a JVM client in Java on the JDK's own HTTP client, or Kotlin if cleared | **not added**: a project a prohibited vendor co-governs, not one that merely contains its contributions; awaiting a decision |

The server runtime's engine is chosen under this policy
(`docs/runtime/adr/0005-linux-engine-reassessment.md`). No engine is
selected yet.

## How it is checked

- `cargo deny check bans licenses sources` enforces licences, sources and the
  crates banned by `deny.toml`. It does not yet encode this policy's vendor
  rule, which is checked by audit.
- `cargo deny check advisories` reports known vulnerabilities. Those
  inherited by the workspace are tracked in the issue tracker and stay
  visible; none is suppressed to make a run pass.
- A new dependency, tool, service or font is checked against this policy
  before it is added, and recorded above if it is admitted with an open
  question.
