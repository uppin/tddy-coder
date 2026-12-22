# 2026-12-22 — Bazel: `tddy-askpass` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 2/11 (PR #1293, `feature/bazel-rust/leaf-crates`)

## Why it was deferred

`tddy-askpass` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-askpass`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-askpass/tests/stdin_relay.rs` | spawns a child process; runs a workspace binary |

`bazel/acceptance/leaf-crates.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **runs a workspace binary** — add the binary as `data` and resolve it through runfiles instead of the cargo target dir / `CARGO_BIN_EXE_*`.
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles.
