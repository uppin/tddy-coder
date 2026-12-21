# 2026-12-22 — Bazel: `tddy-tui` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 11/11 (PR #1302, `feature/bazel-rust/core-crates`)

## Why it was deferred

`tddy-tui` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-tui`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-tui/tests/virtual_tui_ctrl_c_kills_child.rs` | spawns a child process |

`bazel/acceptance/core-crates.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles.
