# Replacing `ring`: a TLS provider assessment

Status: assessment only, 2026-12-14. Nothing here is built or adopted. It
reads source code at the versions named, and nothing was compiled or run.

## Why

`ring` is the cryptography behind rustls in every networking crate,
including the runtime's. Its licence file says that code in it "was sourced
from BoringSSL", Google's library (`ring-0.17.14/LICENSE:4-6`). Under
`dependency-policy.md`, code imported from a vendor is classified by its
origin, and the independence of the project that contains it does not clear
it. `ring` is therefore not cleared, and no exception is granted for it.

The replacement must keep certificate verification and cryptographic
strength as they are, and must not be cryptography written for this project.

## Where `ring` is used

From `cargo tree -i ring` on this branch (`ring` 0.17.14):

| Dependent | What it needs from a provider | Without `ring` |
|---|---|---|
| rustls 0.23.46 | the TLS provider | built with `default-features = false` and a provider given explicitly. The `custom-provider` feature stops a built-in one being picked up implicitly (`lib.rs:307`) |
| rustls-webpki 0.103.16 | signature verification | needs no `ring` feature: the provider supplies the verification algorithms (`lib.rs:64,103-118`) |
| rustls-platform-verifier 0.7.0 | system trust | takes any provider: `Verifier::new(Arc<CryptoProvider>)` on macOS (`apple.rs:59`) and Linux (`others.rs:27,69,121`) |
| hyper-rustls 0.27.9, tokio-rustls 0.26.5 | connectors | their `ring` features only forward to rustls; `with_tls_config` takes any provider (`builder.rs:60,103`) |
| rcgen 0.14.10 | the proxy's certificate authority and leaf certificates | its only key backends are `ring` and aws-lc (`ring_like.rs:50`). Without them, `KeyPair` is gone (`lib.rs:54-55`). The proxy would implement rcgen's `SigningKey` and `PublicKeyData` traits over the new provider's keys (`key_pair.rs:660-663,757-771`) and generate, load and save keys itself (`syndeo-proxy/src/ca.rs:122,158,175,251-259`) |
| quinn-proto 0.11.18, quinn 0.11.11 | HTTP/3 over QUIC | the rustls glue exists only with the `ring` or aws-lc features (`crypto.rs:21-25`). It calls their AES-128-GCM directly for the Retry tag (`crypto/rustls.rs:3-7,194-198,555-559`), and the default endpoint and server configurations need them too (`config/mod.rs:177-188,391-400`; quinn `endpoint.rs:74,104`). Without them: our own implementation of quinn's eight crypto traits (`crypto.rs:28-200`), in effect a fork of the 656-line glue file. HTTP/3 is optional in syndeo-net (used behind `Alt-Svc`) |
| hickory 0.26.3 (DNS over TLS and HTTPS) | the resolver's TLS | its TLS features compile `default_provider()` only under `tls-ring` or `tls-aws-lc-rs` (hickory-net 0.26.4 `src/tls.rs:252-282`): no other provider without a patch. Upstream commit `32bbac6b4ea9` (2026-12-05, "Drop support for ring") leaves only aws-lc on its main branch, which this policy does not clear either |

## Candidates

| Candidate | Checked at | Class | Provenance | Maturity | Coverage | Licence |
|---|---|---|---|---|---|---|
| **rustls-openssl** over **OpenSSL** | rustls-openssl 0.4.2; OpenSSL 3.5.10 (commit `938b2b47`) | the provider is independent (one author). OpenSSL is independent, but **contains code imported from BoringSSL** | X25519: OpenSSL commit `a90def6b537a`, "Add X25519 code from BoringSSL." (2016-02-20). Ed25519: commit `06c6d05faea0`, "largely just a copy of" BoringSSL's code (2017-04-04). Both are in `crypto/ec/curve25519.c`, whose header names neither. ML-KEM and ML-DSA: "ported" and "derived" from BoringSSL (`CHANGES.md:1726,1735`). `ecp_nistp*.c` carry "Copyright 2011 Google Inc.": a direct contribution before BoringSSL existed, not built by default (`Configure:605`) | rustls-openssl 0.4.2 released 2026-10-02, 17 commits in 2026, one maintainer, CI on Ubuntu only. OpenSSL 3.5.10 (LTS) released 2026-12-01 | TLS 1.2 and 1.3; P-256, P-384, P-521, X25519, ML-KEM hybrids; AES-GCM, ChaCha20-Poly1305; ECDSA, Ed25519, RSA PKCS#1 and PSS verification (`verify.rs:21-36`); **QUIC header protection** (`tls13.rs:27,47,69`) | MIT; Apache-2.0 |
| **Graviola** (rustls-graviola) | 0.4.6 | independent; its assembly comes from AWS's s2n-bignum (`README:68-81`) | its x86-64 GHASH is "Written for Graviola" and uses "the arithmetic from" a Linux-kernel patch and BoringSSL's `aes-gcm-avx512-x86_64.pl` at `d5440dd2` (`src/low/x86_64/ghash.rs:1-10`); the aarch64 GHASH is based on it. AES-GCM, and so QUIC's Initial packets, depend on it | 0.4.6 released 2026-12-04, active. Its README calls it "very new" and asks for caution (`README:20`). x86-64 requires ADX, BMI2 and AVX2 | TLS 1.2 and 1.3; X25519, P-256, P-384; AES-GCM, ChaCha20-Poly1305; the verification algorithms needed; **no QUIC** (`suites.rs:33,46,59`) | Apache-2.0 OR ISC OR MIT-0 |
| **rustls-rustcrypto** | 0.1.0-pre.0 | independent | no BoringSSL code found. curve25519-dalek, which it uses, is partly derived from Go's ed25519 (see below) | "DO NOT USE THIS IN PRODUCTION" (`README.md:12`); pre-release only. The p256 and p384 crates say they have never been independently audited | TLS 1.2 and 1.3; X25519, P-256, P-384; AES-GCM, ChaCha20-Poly1305; **QUIC is `todo!()`** (`quic.rs:21-43`) | MIT/Apache-2.0 |
| rustls-mbedcrypto-provider | 0.1.2 (Mbed TLS 2.28.10) | independent; Microsoft and INRIA code in the tree, not compiled | — | Mbed TLS 2.28 is past its support period | no QUIC, no Ed25519 | MPL-2.0 |
| rustls-wolfcrypt-provider | repository head `7088a0ba`; not on crates.io | wolfSSL Inc. | not checked | "alpha" | QUIC not verified | GPL-3.0 |
| rustls-symcrypt | 0.3.0 | Microsoft's project | — | — | no QUIC | — |
| aws-lc-rs | aws-lc-sys 0.45.0 | Amazon's, a fork of BoringSSL (`aws-lc/LICENSE:3`: "AWS-LC is a fork of BoringSSL") | — | — | — | — |

Not assessed: rustls-provider-libcrux-pq, corecrypto bindings (macOS only),
botan-crypto-provider, rustls-cng-crypto (Windows).

## Conclusion

**No maintained provider is cleared as it stands.** Every configuration
also needs a patched hickory for DNS over TLS and HTTPS, and code of our own
to join quinn to the provider (or HTTP/3 dropped).

1. **rustls-openssl with OpenSSL 3.5 LTS, built without its
   BoringSSL-derived code**, is the only configuration that covers
   everything, QUIC included. It would be built from source with
   `no-ecx no-ml-kem no-ml-dsa` (`Configure:478,502-503`), leaving
   `ecp_nistp*` at its default off, linked statically, with a provider
   offering P-256 and P-384 key exchange only.
   - **What it loses:**
     - **X25519 key exchange.** RFC 8446 section 9.1 requires TLS 1.3
       implementations to support secp256r1 and only recommends X25519, so
       compliant servers still connect.
     - **Ed25519 certificates,** which public CAs do not issue.
     - **Post-quantum hybrid key exchange,** which the current `ring`
       provider does not offer either.
   - **What it costs:** building and tracking OpenSSL releases ourselves;
     the vendored `openssl-src` crate trails upstream. It also relies on a
     provider with one maintainer and no macOS CI.
   - **Its open question:** whether a source tree that contains
     BoringSSL-derived files, not compiled, is acceptable. That is the
     owner's decision.
2. **Graviola** is the cleanest code base. It needs a ruling on whether a
   GHASH written for it, following the arithmetic of BoringSSL's and the
   Linux kernel's, counts as imported code or as an independent
   implementation of a public algorithm. It has no QUIC support and calls
   itself very new.
3. **RustCrypto** is not production-ready by its own statement, and has no
   QUIC.
4. Mbed TLS (out of support), wolfSSL (GPL-3.0, alpha), SymCrypt
   (Microsoft) and aws-lc (BoringSSL's fork) are excluded.

## A related finding

curve25519-dalek 4.1.3, used for Ed25519 by `syndeo-keystore` and by
libp2p in `syndeo-peer`, says that portions "were originally derived from
Adam Langley's Go ed25519 implementation", "Copyright (c) 2012 The Go
Authors" (`LICENSE:32-39`).
- The derived code it marks is the 32-bit field backend
  (`src/backend/serial/u32/field.rs:15`, `fiat_u32/field.rs:14`), which
  64-bit targets do not compile.
- Its point models follow Go's naming (`curve_models/mod.rs:104-107`).

It is recorded in the policy's open items as ambiguous. Neither this nor
the TLS question is decided here.

## Not verified

- Nothing was compiled; no configuration above has been shown to build or
  to interoperate.
- The OpenSSL provenance search was over commit messages and file headers,
  so it is not exhaustive.
- Whether `openssl-src` honours those `no-*` options.
- TLS interoperability without X25519, measured against real servers.
- wolfSSL's provenance.

## Next steps, if the owner chooses one

- For option 1: a branch that builds the runtime's TLS (server and client
  only) on rustls-openssl with that OpenSSL build, in CI on Linux. It would
  run the existing TLS tests plus a handshake against public servers with
  X25519 unavailable.
- For option 2: the same, on Graviola.

HTTP/3, DNS over TLS and HTTPS, and the proxy's certificate authority follow
whichever is chosen.
