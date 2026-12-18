# Dependency advisories

**Status as of 2026-12-17.**
- **Scope.** This file assesses the RustSec findings against v0.3.0's
  `Cargo.lock` (issue #87). For each, it records what changed, what remains,
  and the vendor-policy findings for the components involved.
- **It is not a compliance claim.** Syndeo does not yet conform to its
  dependency policy:
  - Google: prohibited.
  - Microsoft and Meta: avoided, with explicit, narrow exceptions only.
  - It applies to transitive dependencies too.
- **CI's check.** CI runs `cargo deny check advisories --locked` in the
  `cargo-deny` job. That covers the default-feature graph, for the four
  targets in `deny.toml`. The existing ignore list in `deny.toml` is
  unchanged. Nothing here adds to it.

## What ships

- **CLI archives** (Linux x86_64 and aarch64, macOS aarch64): `syndeo`
  (`syndeo-shell`), `syndeo-net`, `syndeo-keystore`, `syndeo-agent`,
  `syndeo-proxy`, `syndeo-ui`.
- **Syndeo.app** (macOS package): adds `syndeo-app`, which includes
  `syndeo-webkit`. Its proxy is `syndeo-proxy`.
- **Not in any release:** `syndeo-servo` (the off-by-default `renderer`
  feature). The weekly `servo-advisories` job reports its advisories. They
  are outside this file.

Each crate's reach below was checked with `cargo tree -e normal`, for each
release target, over the packages the release builds together.

## Findings against v0.3.0

| Crate in v0.3.0 | Findings | In released binaries | Path | Now | Status |
|---|---|---|---|---|---|
| serde, serde_core, serde_derive 1.0.229; pin-project-lite 0.2.17 | yanked | all | everywhere | 1.0.230; 0.2.19 | fixed |
| serde_json 1.0.151 | RUSTSEC-2026-0649, -0650, -0659 | all | everywhere | 1.0.157 | fixed |
| url 2.5.8 | RUSTSEC-2026-0592 | all | everywhere | 2.5.9, with form_urlencoded 1.2.3 | fixed |
| quinn-proto 0.11.18, quinn-udp 0.5.15 | RUSTSEC-2026-0523, -0524; RUSTSEC-2026-0538 | `syndeo-net`, `syndeo-proxy` (also the app's proxy) | quinn ← h3-quinn ← `syndeo-net` (HTTP/3) | 0.11.19, 0.5.16 | fixed |
| snow 0.9.6 | RUSTSEC-2026-0626 | `syndeo-net`, `syndeo-proxy` | libp2p-noise 0.44 ← `syndeo-peer` ← `syndeo-net` | 0.9.7 | fixed |
| cookie 0.18.2 | RUSTSEC-2026-0594 | Syndeo.app | wry ← `syndeo-webkit` ← `syndeo-app` | 0.18.4 | fixed. The affected `PrivateJar` (cookie's `private` feature) was never compiled in |
| wasmtime 48.0.8, with Cranelift 0.135.8 and Pulley 48.0.8 | 22: RUSTSEC-2026-0566 to -0573, -0633 to -0643, -0646 to -0648 | `syndeo-agent` | direct | 48.0.11, with Cranelift 0.135.11 and Pulley 48.0.11 | fixed. Three newer advisories are below. The vendor finding is unresolved (below) |
| owned_ttf_parser 0.25.1 | yanked | none: compiled for none of the targets checked | ab_glyph ← sctk-adwaita ← winit | 0.25.3 | fixed |
| curve25519-dalek 4.1.3 | RUSTSEC-2026-0620 | `syndeo-keystore`, `syndeo-net`, `syndeo-proxy` | ed25519-dalek 2.2 ← `syndeo-keystore` and libp2p-identity 0.2; x25519-dalek 2.0 and libp2p-noise 0.44 ← `syndeo-peer` | unchanged | **open: remediation incomplete** |

wasmtime is built with `cranelift`, `runtime`, `std`, `gc`, `gc-drc` and
`wat` only:
- **Not compiled:** WASI, wasi-http and the component model. Several of the
  22 advisories concern those parts.
- **Reached:** the GC, Cranelift and core-runtime advisories.

48.0.11 fixes all 22.

## RUSTSEC-2026-0620 (curve25519-dalek): open

- **A fixed release exists.** curve25519-dalek 5.1.0 was published on
  2026-11-29, and the advisory lists `patched = [">= 5.1.0"]`.
  - An earlier assessment said no fixed release existed. That was wrong.
  - cargo-deny's own report gives the actual obstacle: three dependents'
    version requirements preclude the update.
  - No 4.x release is patched. 4.2.0 is inside the affected range.
- **What blocks it.**
  - ed25519-dalek 2.2.0, x25519-dalek 2.0.1 and libp2p-noise 0.44.0 all
    require `^4`.
  - ed25519-dalek 2 is a direct dependency of `syndeo-keystore`, and also
    of libp2p-identity 0.2.
- **Exposure.**
  - The advisory concerns the AVX-512 backend. For 4.0.0 to 4.1.3, that
    backend is used only if the crate is compiled with nightly Rust and the
    CPU has `avx512ifma` and `avx512vl`.
  - Releases are built with stable Rust (`rust-toolchain.toml`,
    `.github/workflows/release.yml`), and nothing sets
    `curve25519_dalek_backend`. So the released binaries do not use the
    affected backend.
  - That is an assessment of exposure, not a fix. The affected version is
    still compiled in, and `cargo-deny` still fails on this advisory. No
    exception is added for it.
- **Remediation.**
  - It needs dalek 5.1 throughout. That means ed25519-dalek 3 and
    x25519-dalek 3, which arrive only with libp2p's current releases:
    - libp2p-identity 0.3;
    - libp2p-noise 0.47, with snow 0.10;
    - libp2p-core 0.44 and libp2p-swarm 0.48;
    - their matching kad, identify, request-response, tcp and yamux
      crates.
  - That is a migration of `syndeo-peer` and `syndeo-keystore`, and it is
    not part of this change. It uses only published upstream releases: no
    patched or forked cryptography.
  - What it must show:
    - existing stored keys and peer identities read back unchanged;
    - a peer built from v0.3.0 and a migrated peer still complete the Noise
      handshake and exchange data.

## wasmtime 48.0.12: three newer advisories, not yet in RustSec

wasmtime 48.0.12 was published on 2026-12-17, after this change was
prepared. It fixes three advisories that affect 48.0.11. On that day RustSec
had not yet imported them, so `cargo-deny` does not report them yet. It will
once they are imported.

| Advisory | Severity (upstream) | Needs | In Syndeo's build |
|---|---|---|---|
| GHSA-pjcp-54pf-p75p | high | the Winch compiler | not compiled: no `winch` feature; the engine uses Cranelift, the default |
| GHSA-gcf4-4grr-pjg8 | medium | async support (fibers) | not compiled: no `async` feature |
| GHSA-2fwf-9c8x-wc25 | low | a host function that moves its `Caller` or `Store` to another thread during a call | GC is compiled. But `syndeo-agent` refuses any module that imports anything, so a tool has no host functions to call |

All three are judged unreachable here. That is a judgement, not a fix.
Moving to 48.0.12 is a separate change.

## Vendor findings for these components

A metadata match (repository, authors) is a lead. It is not an audit of
governance, funding or maintainer affiliation. Findings already recorded
for the runtime branch are repeated where they apply here.

| Component | Vendor and kind of control | Used for | Where | Replacement | Status |
|---|---|---|---|---|---|
| wasmtime, Cranelift, Pulley | Bytecode Alliance projects (github.com/bytecodealliance/wasmtime). The Alliance's members include Google and Microsoft, and its board has a member director from Microsoft. It documents project-level governance (bytecodealliance.org/about, read 2026-12-16). Under the policy, a foundation membership or a board seat does not by itself make a project vendor-controlled, and does not make it compliant | running agent tools as sandboxed Wasm | `syndeo-agent`, in every CLI archive | not assessed | **unresolved**: governance, and source provenance (below). Patched within 48.x; no clearance is implied |
| `ring` | independent project containing code sourced from BoringSSL (Google's) | TLS cryptography for rustls, QUIC, and Noise | every networking crate | no maintained provider is cleared | present; not cleared, no exception |
| quinn, quinn-proto, quinn-udp; h3, h3-quinn | quinn-rs and hyperium projects; independent by crate metadata | HTTP/3 | `syndeo-net`, `syndeo-proxy` | none needed | recorded; through rustls, quinn uses `ring` (above) |
| snow; libp2p-* | snow: an independent maintainer. rust-libp2p: the libp2p project (crate authors field: Parity Technologies) | the peer network, with the Noise handshake | `syndeo-peer` ← `syndeo-net` | none needed | recorded. `zerocopy` (Google's) arrives through `rand`'s ChaCha backend (`ppv-lite86`), which libp2p depends on: present, recorded until removed |
| curve25519-dalek, ed25519-dalek, x25519-dalek | the dalek-cryptography project, independent. Portions are "originally derived from" Go's ed25519 (Google's Go project): the 32-bit field backend, which is not compiled on 64-bit targets | Ed25519 signing, X25519 | `syndeo-keystore`; libp2p | none chosen | ambiguous; owner decision |
| cookie; wry | cookie-rs, independent maintainers. wry: the Tauri Programme within the Commons Conservancy | cookies in wry's WebKit integration | Syndeo.app | none needed | recorded |
| winit, sctk-adwaita, ab_glyph, owned_ttf_parser | rust-windowing; independent maintainers | Wayland window decorations | `Cargo.lock` only: compiled for no supported target | none needed | lock-only |
| serde, serde_json, url, form_urlencoded, pin-project-lite | independent projects | serialisation and URLs | everywhere | none needed | recorded |

**wasmtime's source provenance, as far as checked.**
- **What was checked.** A text search of the 48.0.11 sources of wasmtime,
  its internal crates, Cranelift and Pulley.
- **No vendor headers found.** No copyright header names Google, Microsoft or
  Meta.
- **Notes of copied code:**
  - the macOS trap handler is "largely just copied from SpiderMonkey"
    (Mozilla's engine), and is compiled on macOS;
  - two code sequences are noted as taken from LLVM.
- **Not checked.** A search for headers is not a provenance audit, and the
  wider question stays open.

## How the lock change was checked

- **Scope.** The lock differs from v0.3.0's in exactly 44 records:
  - 37 packages change version (all from crates.io);
  - 7 records change only their edge to cookie 0.18.4.
- **Each new record.**
  - Its checksum equals the crates.io index's, and none is yanked.
  - It depends on the same packages as the version it replaces.
  - Its edges resolve to the same versions, except edges inside the set
    being updated, and serde_json's optional edge to foldhash 0.2.0. That
    package is already locked, and no feature here enables it.
- **What cargo moved and was put back.** A local `cargo update` (cargo
  1.98.1) also moved unrelated edges, to older `windows-sys`, `socket2`,
  `syn` and `getrandom`. Those records were restored byte for byte.
- **Acceptance.** `cargo metadata --locked` accepts the result. It refuses a
  lock with a mismatched edge, as checked.
