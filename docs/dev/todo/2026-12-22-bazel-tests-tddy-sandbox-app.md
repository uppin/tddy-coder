# 2026-12-22 — Bazel: `tddy-sandbox-app` seatbelt test has not been run under Bazel

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 19/19 (`feature/bazel-rust-2/zed-cmake`, PR #1317) — build(bazel): build tddy-zed-extensions with a hermetic cmake, then index-daemon, lsp-executor, tools and sandbox-app

## Why it was deferred

`packages/tddy-sandbox-app/tests/sandboxed_codebase_seatbelt_acceptance.rs` is `#![cfg(target_os = "macos")]`. It is a
`seatbelt` non-hermetic target (`#bazel-only-rust` 2/16), with the `tddy-sandbox-runner` and `tddy-tools` binaries staged
for it, and `scripts/bazel-acceptance.sh` runs it on macOS. CI is `ubuntu-24.04`, where it holds no test, so it has not
been run since it became a target.

## What would close it

- On a Mac: `bazel test --config=seatbelt //packages/tddy-sandbox-app:nonhermetic-test-sandboxed_codebase_seatbelt_acceptance`,
  and fix what it reports.
