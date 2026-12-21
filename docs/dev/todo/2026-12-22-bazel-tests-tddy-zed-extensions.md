# 2026-12-22 — Bazel: `tddy-zed-extensions` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 8/11 (PR #1299, `feature/bazel-rust/session-libs`)

## Why it was deferred

`tddy-zed-extensions` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-zed-extensions`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-zed-extensions/tests/code_actions.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-zed-extensions/tests/language_server_acceptance.rs` | spawns a child process; runs a workspace binary; runs git |
| `packages/tddy-zed-extensions/tests/wasm_command_acceptance.rs` | runs a workspace binary |

`bazel/acceptance/session-libs.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **runs a workspace binary** — add the binary as `data` and resolve it through runfiles instead of the cargo target dir / `CARGO_BIN_EXE_*`.
- **runs git** — provide git as a declared tool (host git through a toolchain or a hermetic git) and allow it in the sandbox.
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles.
