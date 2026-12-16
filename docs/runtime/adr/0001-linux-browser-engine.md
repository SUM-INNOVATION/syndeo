# ADR 0001: The Linux browser engine

- Status: **Withdrawn** (2026-12-13). Superseded by
  [ADR 0005](0005-linux-engine-reassessment.md).
- Deciders: implementation engineer; reviewer: the founder's reviewing agent.

## What it decided

A Chromium-based runtime driven over the Chrome DevTools Protocol on a
private pipe, with Chrome for Testing in CI and a distribution Chromium
package proposed for production.

## Why it was withdrawn

The same day, the founder set an architecture constraint: Syndeo does not
install, download, bundle or depend on Chromium, Google Chrome, Chrome for
Testing, CEF, or an automation package that downloads Chromium indirectly.
A dependency policy followed. It covers engines, libraries, tools and
services, and is held by the project owner.

## What happened to the work

- The Chromium backend (CDP client, launcher, page adapter), the Chrome for
  Testing pin, its download script, the AppArmor setup and the CI
  installation steps were removed. None had been committed, pushed or run,
  and no Chromium binary was ever downloaded to disk (the pin's hashes were
  computed by streaming). The removal audit is in `engineering-log.md`.
- What did not depend on Chromium was kept: the engine-neutral core, the
  API and server, authorization, the control state machine, the egress
  proxy, the Rust client, the mock engine and the contract tests.
- The real-browser tests became engine-neutral requirements
  (`tests/browser.rs`); they stay blocked until a backend is permitted.
- The isolation rules became engine-neutral (ADR 0004).
