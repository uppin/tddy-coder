# 2026-12-05 — A stopped Coder workspace is named as stopped, and followers stop hammering it

**Type:** Fix

`WatchBackoff::on_terminal_unreachable` jumps the detach watcher's next probe to its cap, and
the kind reaches the watcher through `TmuxUnreachable { reason, terminal }` from the target
tmux location; `watch_until_gone` logs the reason once per change of reason. Final measurement:
`src/cli_session_manager/tmux_reattach.rs` is 534 production lines (525 before this PR) — over
the 500 budget, not split here: Deferred to the #bounds sweep node (operator 2026-12-05); see
`docs/code-issues/oversized-file-tmux-reattach.md`. (tddy-cli-sessions)
