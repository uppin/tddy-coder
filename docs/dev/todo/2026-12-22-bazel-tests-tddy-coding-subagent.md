# 2026-12-22 — Bazel: `tddy-coding-subagent` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 9/19 (`feature/bazel-rust-2/daemon-kernel`, PR #1311) — build(bazel): build daemon-kernel, terminal-rpc, tool-engine and the other daemon crates with Bazel

## Why it was deferred

`tddy-coding-subagent` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-coding-subagent`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-coding-subagent/tests/coding_agent_session_acceptance.rs` | spawns a child process; runs a workspace binary |
| `packages/tddy-coding-subagent/tests/conversation_updates_acceptance.rs` | runs a workspace binary |
| `packages/tddy-coding-subagent/tests/headless_session_permission_yield.rs` | writes and runs an executable |
| `packages/tddy-coding-subagent/tests/headless_session_turns.rs` | writes and runs an executable |
| `packages/tddy-coding-subagent/tests/main_agent_answer_acceptance.rs` | runs a workspace binary |
| `packages/tddy-coding-subagent/tests/permission_defer_acceptance.rs` | runs a workspace binary |
| `packages/tddy-coding-subagent/tests/permission_frames_acceptance.rs` | runs a workspace binary |
| `packages/tddy-coding-subagent/tests/permission_yield_acceptance.rs` | runs a workspace binary |
| `packages/tddy-coding-subagent/tests/session_hooks_lifetime.rs` | runs a workspace binary |

`bazel/acceptance/daemon-kernel.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests, PR #1308)
- **runs a workspace binary** — `test_bins` from `#bazel-rust-2` 4/19 (test-bins): the binary as `data`, `CARGO_BIN_EXE_*` / `TDDY_WORKSPACE_BIN_DIR` pointing into the runfiles
- **writes and runs an executable** — the darwin sandbox may not let a test run a file it wrote into `TEST_TMPDIR` (skill lesson 31): check the stub in as `data`, or `no-sandbox`
