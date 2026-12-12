# 2026-12-12 — Antigravity OverlayDir MCP registration, session_id slot wiring, and resume.rs split

**Type:** Feature

`#agy-orchestrator` 3/4 ([#1215](https://github.com/uppin/tddy-coder/pull/1215)).

- Extended `carry_on_the_tool_server` in `cli_agent_steps.rs` to register `tddy-tools --mcp` for `McpSlot::OverlayDir` alongside `McpSlot::File`, carrying `TDDY_*` variables only in the registration `env` (never in the agent process).
- Added `HostLaunchSlots::session_id` in `cli_agent_steps/host_launch_slots.rs` and passed `session_id` from `opencode_cli_spawn.rs` and `opencode_cli_spawn/resume.rs`.
- Closed `code-issues/oversized-file-opencode-cli-spawn-resume.md`: split `opencode_cli_spawn/resume.rs` (`727 → 728 → 490` production lines) via `tddy-tools restructure` into `opencode_cli_spawn/resume/tmux_probe.rs` (90 production lines) and `opencode_cli_spawn/resume/session_record.rs` (180 production lines).
- Kept `wire_session_agent` unchanged (`96` lines; `code-issues/complexity-cli-agent-steps-wire-session-agent.md` remains open).

See [module-layout.md](../module-layout.md) and the [cross-package entry](../../../../docs/dev/changesets/2026-12-12-agy-orchestrator-managed-workflow.md).
