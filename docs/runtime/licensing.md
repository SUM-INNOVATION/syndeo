# Dependency and licensing inventory: the browser runtime

Read 2026-12-13 from the branch's `Cargo.lock`:
- `cargo tree -e normal -f '{p}|{l}'` for the dependency trees;
- `cargo deny check` for policy.

This is engineering inventory, not legal advice. The items marked
**founder/counsel** need a decision by someone authorized to make it.

## Syndeo's own license (pre-existing)

- `Cargo.toml` declares `license = "MIT OR Apache-2.0"` for every crate.
- The repository's `LICENSE` contains the MIT text only. There is no
  `LICENSE-APACHE` and no `NOTICE`.
- Release archives ship `LICENSE` and no third-party notices
  (`baseline.md` Q10).

**founder/counsel:** either add the Apache-2.0 text, or declare MIT only. In
either case, add third-party notices to distributed binaries (below).

## The runtime's Rust dependencies

Counted with `cargo tree -e normal --target x86_64-unknown-linux-gnu`,
registry crates only, deduplicated:

| Crate | Crates linked | Note |
|---|---|---|
| `syndeo-runtime` before this branch extracted `syndeo-reach` | 261 | 124 came only through `syndeo-net` (libp2p, quinn, snow, h3…) |
| `syndeo-runtime` now | **128** | uses `syndeo-reach` (std only); `getrandom` directly instead of `rand`, which removed `rand_chacha`, `ppv-lite86` and `zerocopy` |
| `syndeo-runtime-client` | 106 | the same `getrandom` change |

Licenses in `syndeo-runtime`'s 128 crates (SPDX expressions as declared):

| License expression | Crates |
|---|---|
| MIT OR Apache-2.0 (incl. `Apache-2.0 OR MIT`, `Apache-2.0 / MIT`) | 76 |
| MIT | 26 |
| Unicode-3.0 (ICU crates, via `url` → `idna`) | 18 |
| ISC | 2 |
| Apache-2.0 OR ISC OR MIT (rustls family) | 2 |
| Apache-2.0 AND ISC (`ring`) | 1 |
| BSD-3-Clause (`subtle`) | 1 |
| Unlicense OR MIT | 1 |
| (MIT OR Apache-2.0) AND Unicode-3.0 | 1 |

- Everything is inside `deny.toml`'s allowlist.
- `cargo deny check licenses`: ok.
- No copyleft licenses are in the runtime or the client.
- TLS is rustls with the `ring` provider. OpenSSL and native-tls are
  banned, and not present.

**Obligation:** MIT, BSD, ISC and Unicode-3.0 require their notices to go
with binary distributions. Apache-2.0 requires NOTICE files to be passed on
where they exist. **Planned:**
- generate a third-party notices file at release time with a
  license-aggregation tool (for example `cargo-about`, MIT/Apache-2.0
  licensed);
- add it to every runtime artifact and container image.

Not implemented.

## Advisories (RustSec database as fetched 2026-12-13)

| Where | Finding | State |
|---|---|---|
| Whole workspace, already on `main` / v0.3.0 | 36 errors with CI's default-feature run: yanked `serde`/`serde_core`/`serde_derive` 1.0.229 and `pin-project-lite` 0.2.17; `serde_json` 1.0.151 (3 advisories, incl. depth-limit bypass); `url` 2.5.8 (stack overflow in `Url::origin()` on nested `blob:`); `quinn-proto`/`quinn-udp`; `snow` 0.9.6; `curve25519-dalek` 4.1.3; `cookie` 0.18.2; 22 in `wasmtime` 48; and, yanked later the same day, `owned_ttf_parser` (egui's font stack). CI's own command (`cargo deny --locked check advisories`): **37 errors on `83e1814`: 32 vulnerabilities, 5 yanked** | pre-existing; see below |
| Fixed on this branch | serde 1.0.230, serde_json 1.0.157, url 2.5.9, pin-project-lite 0.2.19, form_urlencoded 1.2.3: patch-level `cargo update -p …`, no API change | implemented. The workspace still builds, and its tests are run again on this branch (`engineering-log.md`). This changes the desktop app's lockfile too, so it is proposed as its own commit |
| Left: **29 errors on the branch**, none new | quinn, snow, curve25519-dalek (through `syndeo-net` → `syndeo-peer`); cookie (through `syndeo-webkit` → `syndeo-app`); wasmtime (through `syndeo-agent`); yanked `owned_ttf_parser` 0.25.1 (through `syndeo-ui`, and on some targets `syndeo-webkit`/`syndeo-app`) | not in the runtime's tree any more. They remain in the desktop and CLI binaries. Tracked in #87 (`risks.md` R-08) |

CI's advisory gate (`ci.yml` job `deny`) fails today on `main` itself,
because the database moved since v0.3.0. The branch fixes the 8 findings in
crates the runtime uses, with patch updates only. CI's other deny check
(`--all-features check licenses bans sources`) passes on the branch.

## Browser engine

None. The Chromium backend, its Chrome for Testing pin and its download
script were removed on 2026-12-13 (architecture constraint: no Chromium,
Chrome, Chrome for Testing or CEF). They were never committed or
redistributed. The candidate engines' licenses and bundled components are
assessed in ADR 0005; none is chosen.

## Test and CI-only material

- `rcgen`, `tempfile`: dev-dependencies, MIT OR Apache-2.0.
