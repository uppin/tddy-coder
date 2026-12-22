# 2026-12-22 — Bazel: `tddy-workspace-bins` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 2/11 (PR #1293, `feature/bazel-rust/leaf-crates`)

## Why it was deferred

`tddy-workspace-bins` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-workspace-bins`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-workspace-bins/tests/workspace_bins_acceptance.rs` | runs a workspace binary |

`bazel/acceptance/leaf-crates.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **runs a workspace binary** — add the binary as `data` and resolve it through runfiles instead of the cargo target dir / `CARGO_BIN_EXE_*`.
