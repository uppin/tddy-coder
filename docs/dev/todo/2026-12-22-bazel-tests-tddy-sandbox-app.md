# 2026-12-22 — Bazel: `tddy-sandbox-app` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 19/19 (`feature/bazel-rust-2/zed-cmake`, PR #1317) — build(bazel): build tddy-zed-extensions with a hermetic cmake, then index-daemon, lsp-executor, tools and sandbox-app

## Why it was deferred

`tddy-sandbox-app` builds under Bazel and its other tests run there. I ran every planned exclusion (skill lesson 34): 1 of 2 passes as it is (`agent_from_spec_acceptance`).
cargo still runs the other (`./test -p tddy-sandbox-app`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-sandbox-app/tests/sandboxed_codebase_seatbelt_acceptance.rs` | needs the `tddy-sandbox-runner` **and** `tddy-tools` binaries (`build tddy-tools first`) — two packages, and a test finds its workspace binaries in one directory — and applies a seatbelt profile of its own, which macOS refuses inside Bazel's sandbox (skill lesson 51) |

`bazel/acceptance/zed-cmake.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **two binaries** — closed by `#bazel-rust-3` 3/10: `tddy-tools-cli` is on Bazel and `test_bins` with `stage_test_bins = True` stages binaries of several packages into one `TDDY_WORKSPACE_BIN_DIR` (`bazel/bin_dir.bzl`). Only the seatbelt below keeps the file out.
- **the seatbelt** — run it with `no-sandbox` (the `test_tags` of `#bazel-rust-2` 5/19, PR #1308); a nested seatbelt cannot work, as for `tddy-sandbox-darwin` (`#bazel-rust-2` 12/19).
