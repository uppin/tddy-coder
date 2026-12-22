# 2026-12-22 — Bazel: `tddy-session-driver` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 18/19 (`feature/bazel-rust-2/agent-launch`, PR #1316) — build(bazel): build coder, agent-launch, session-driver and their peers with Bazel

## Why it was deferred

`tddy-session-driver` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-session-driver`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-session-driver/tests/coder_live_production.rs` | spawns a child process; runs a workspace binary |
| `packages/tddy-session-driver/tests/session_driver_acceptance.rs` | spawns a child process; runs a workspace binary |
| `packages/tddy-session-driver/tests/session_driver_hooks_acceptance.rs` | spawns a child process; runs a workspace binary |
| `packages/tddy-session-driver/tests/session_driver_one_call_acceptance.rs` | spawns a child process; runs a workspace binary |

`bazel/acceptance/agent-launch.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests, PR #1308)
- **runs a workspace binary** — `test_bins` from `#bazel-rust-2` 4/19 (test-bins): the binary as `data`, `CARGO_BIN_EXE_*` / `TDDY_WORKSPACE_BIN_DIR` pointing into the runfiles
