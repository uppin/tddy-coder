# 2026-12-21 — The launch settles its recorded call, and `attached` reaches the start stream

**Type:** Feature

PR [#1272](https://github.com/uppin/tddy-coder/pull/1272) (`#start-tab` 2/8).

`launch_on_target` builds the agent's client through `RemoteShell::interactive_call` and settles
the recorded call — two `settle_launch_call` calls, no new parameter: `Unreachable` when the PTY
client fails to spawn, and after `judge_the_start` via the new
`src/remote_agent_launch/launch_call.rs` (`Started` → `Attached`, `ExitedDuringStartup { status }`
→ `Exited { code }`, `NeverStarted` → `Unreachable`). The settling logic lives in that module, so
the oversized `remote_agent_launch.rs` gains no new logic of its own; re-measured at the wrap it is
697 → 719 production lines (to `mod tests`) and its
[oversized-file record](../code-issues/oversized-file-remote-agent-launch.md) stays open, as does
the `launch_on_target` parameter-count record. `ProgressCalls` (`cli_session_worktree.rs`,
667 → 668 production lines) maps `Attached` to `OUTCOME_ATTACHED`, and the start log renders an
attached call as a succeeded line with its duration. This PR also filed
`docs/dev/todo/2026-12-20-session-token-in-target-argv.md`: the session token still travels in the
target command's argv — recording masks it, sending it differently stays open.

Cross-package record: [2026-12-21-start-tab-launch-call.md](../../../../docs/dev/changesets/2026-12-21-start-tab-launch-call.md).
