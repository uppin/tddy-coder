# 2026-12-08 — pty_spawn.rs is over the 500-production-line budget

**Category:** Oversized file
**Source:** `#live-truth` 1/5 ([PR #1180](https://github.com/uppin/tddy-coder/pull/1180)), `/pr-wrap` 3.5 file-length gate

`packages/tddy-cli-sessions/src/cli_session_manager/pty_spawn.rs` reached **530 production lines**
(496 before #1180), over the 500 budget. #1180 added the main's start announcement
(clear the close's no-hold mark, send `AgentStart` on main registration) and the end-cause
computation in `spawn_terminal_cleanup` — behaviour the plan places in this file, with no split
planned for it.

`spawn_tool_on` already carries
[`complexity-pty-spawn-spawn-tool-on`](../../tddy-cli-sessions/docs/code-issues/complexity-pty-spawn-spawn-tool-on.md)
(84 lines, its `extract_method` waiting on the restructure engine's fully-qualified associated-type
fix). The natural decomposition is the same one: extract the spawn/registration half from the
end-handling half, by `extract_method` through `/code-restructuring`, once the engine fix lands.

Deferred by the operator's standing rule for this stack: no restructuring or file splits beyond what
the plan says; the deferral is recorded instead. Revisit at the next bounds sweep or when the engine
fix lands.
