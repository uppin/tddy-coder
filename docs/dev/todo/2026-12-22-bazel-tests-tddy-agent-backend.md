# 2026-12-22 — Bazel: `tddy-agent-backend` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust` 10/11 (PR #1301, `feature/bazel-rust/agent-backend`)

## Why it was deferred

`tddy-agent-backend` builds under Bazel, but these tests do not run there. The operator scoped the Bazel build to
unit tests and integration tests that run on ports / in-memory adapters, and left out tests that need
external binaries, git, containers, a sandbox or a nix shell (planning interview, 2026-12-22). cargo
still runs every one of them (`./test -p tddy-agent-backend`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-agent-backend/tests/headless_protocol_unit.rs` | spawns a child process; runs git |
| `packages/tddy-agent-backend/tests/session_pointer.rs` | spawns a child process; runs git |

`bazel/acceptance/agent-backend.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **runs git** — provide git as a declared tool (host git through a toolchain or a hermetic git) and allow it in the sandbox.
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles.
