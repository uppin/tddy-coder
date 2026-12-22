# 2026-12-22 — Bazel: `tddy-cli-sessions` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 18/19 (`feature/bazel-rust-2/agent-launch`, PR #1316) — build(bazel): build coder, agent-launch, session-driver and their peers with Bazel

## Why it was deferred

`tddy-cli-sessions` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-cli-sessions`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-cli-sessions/tests/agent_end.rs` | writes and runs an executable |
| `packages/tddy-cli-sessions/tests/agent_env_allow_list.rs` | writes and runs an executable |
| `packages/tddy-cli-sessions/tests/capture_recorder.rs` | writes and runs an executable |
| `packages/tddy-cli-sessions/tests/exit_hook.rs` | writes and runs an executable |
| `packages/tddy-cli-sessions/tests/tmux_agent_end.rs` | spawns a child process |
| `packages/tddy-cli-sessions/tests/tmux_clipboard.rs` | spawns a child process |
| `packages/tddy-cli-sessions/tests/tmux_mouse.rs` | spawns a child process |
| `packages/tddy-cli-sessions/tests/tmux_pane_start_and_kill.rs` | spawns a child process |
| `packages/tddy-cli-sessions/tests/tmux_reattach.rs` | spawns a child process |

`bazel/acceptance/agent-launch.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **writes and runs an executable** — the darwin sandbox may not let a test run a file it wrote into `TEST_TMPDIR` (skill lesson 31): check the stub in as `data`, or `no-sandbox`
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests, PR #1308)
