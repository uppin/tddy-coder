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
| `packages/tddy-agent-backend/tests/acp_driver_acceptance.rs` | spawns a child process; runs a workspace binary |
| `packages/tddy-agent-backend/tests/acp_driver_stream_acceptance.rs` | spawns a child process; runs a workspace binary |
| `packages/tddy-agent-backend/tests/claude_acp_on_driver_acceptance.rs` | runs a workspace binary |
| `packages/tddy-agent-backend/tests/conversation_id_adapter_unit.rs` | runs a stub `agent` shell script the test writes into its temp dir; the darwin sandbox does not let it run (2 of its 5 tests time out at 5 s; all pass unsandboxed) |
| `packages/tddy-agent-backend/tests/headless_protocol_unit.rs` | spawns a child process; runs git |
| `packages/tddy-agent-backend/tests/session_pointer.rs` | spawns a child process; runs git |
| `packages/tddy-agent-backend/tests/spec_headless_turn_deadline.rs` | spawns a child process |

`bazel/acceptance/agent-backend.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **runs a workspace binary** — add the binary as `data` and resolve it through runfiles instead of the cargo target dir / `CARGO_BIN_EXE_*`.
- **runs git** — provide git as a declared tool (host git through a toolchain or a hermetic git) and allow it in the sandbox.
- **runs a stub executable it writes at run time** — declare the stub as a Bazel `data` file (a checked-in script), or run the test with a sandbox profile that allows executing files under `TEST_TMPDIR`.
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles.
