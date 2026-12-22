# 2026-12-22 — Bazel: `tddy-lsp-executor` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 19/19 (`feature/bazel-rust-2/zed-cmake`, PR #1317) — build(bazel): build tddy-zed-extensions with a hermetic cmake, then index-daemon, lsp-executor, tools and sandbox-app

## Why it was deferred

`tddy-lsp-executor` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-lsp-executor`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-lsp-executor/tests/e2e_test.rs` | runs a workspace binary |

`bazel/acceptance/zed-cmake.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **runs a workspace binary** — `test_bins` from `#bazel-rust-2` 4/19 (test-bins): the binary as `data`, `CARGO_BIN_EXE_*` / `TDDY_WORKSPACE_BIN_DIR` pointing into the runfiles
