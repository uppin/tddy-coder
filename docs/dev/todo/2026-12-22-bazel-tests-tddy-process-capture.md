# 2026-12-22 — Bazel: `tddy-process-capture` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 5/11 (PR #1296, `feature/bazel-rust/runtime-libs`)

## Why it was deferred

`tddy-process-capture` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-process-capture`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-process-capture/tests/capture_budget.rs` | spawns a child process |
| `packages/tddy-process-capture/tests/linux_capture.rs` | spawns a child process |
| `packages/tddy-process-capture/tests/macos_capture.rs` | spawns a child process |
| `packages/tddy-process-capture/tests/tree_capture.rs` | spawns a child process |

`bazel/acceptance/runtime-libs.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles.
