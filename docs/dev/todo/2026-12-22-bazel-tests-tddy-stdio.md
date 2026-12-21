# 2026-12-22 — Bazel: `tddy-stdio` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 9/11 (PR #1300, `feature/bazel-rust/rpc-transports`)

## Why it was deferred

`tddy-stdio` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-stdio`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-stdio/tests/rpc_over_stdio.rs` | spawns a child process; runs a workspace binary |

`bazel/acceptance/rpc-transports.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **runs a workspace binary** — add the binary as `data` and resolve it through runfiles instead of the cargo target dir / `CARGO_BIN_EXE_*`.
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles.
