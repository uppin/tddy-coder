# Antigravity Managed Workflow via Per-Session MCP & Prompt Overlay (`n3`) — PRD

**Date**: 2026-12-11
**PRD Type**: Enhancement

## Affected Features

- **Primary Feature**: [Managed Codebase Workflow](../ft/coder/managed-codebase-workflow.md)
- **Related Feature 1**: [Claude CLI Session](../ft/daemon/claude-cli-session.md) (spec-driven `managed_workflow` and `operator_notify`)
- **Related Feature 2**: [Cursor CLI Session](../ft/daemon/cursor-cli-session.md)

## Summary

Enable `managed_workflow` and `operator_notify` for `antigravity-cli` by registering `tddy-tools --mcp` and delivering system prompts/notify guidance through the per-session `.tddy/agy/<session_id>/` overlay directory introduced in `n1`.

## Background

`specs/antigravity.yaml` currently lacks MCP and prompt-injection support (`mcp: unsupported`, `instructions.append_system_prompt: None`, `capabilities: [hooks]` from `n1`). Live `agy` probes verified that `<worktree>/.tddy/agy/<session_id>/.agents/mcp_config.json` spawns registered stdio MCP servers and `<worktree>/.tddy/agy/<session_id>/AGENTS.md` auto-loads alongside the worktree's `AGENTS.md`. Additionally, `agy`'s default 180s MCP timeout and foreground tool execution would break long-running `WaitSessionWatchEvents`, `WaitProjectNotifications`, and `WaitForTask` calls unless configured with `"timeoutSeconds": -1` and `"background": "always"`.

## Proposed Changes

### What's Changing
- Add `McpFormat::AntigravityMcpJson` (`timeoutSeconds: -1`, plus `"tools": { "WaitSessionWatchEvents": { "background": "always" }, "WaitProjectNotifications": { "background": "always" }, "WaitForTask": { "background": "always" } }`) and `McpSlot::OverlayDir` (or overlay rendering under `<workdir>/.tddy/agy/<session_id>/.agents/mcp_config.json` with `--add-dir <overlay>`).
- Extend `InstructionsSlot` with an overlay delivery option writing `<workdir>/.tddy/agy/<session_id>/AGENTS.md` when `append_system_prompt_file` is supplied and no `--append-system-prompt-file` flag exists.
- Add `session_id: Option<String>` to `SlotInputs` and deduplicate `--add-dir <workdir>/.tddy/agy/<session_id>` when multiple slots (hooks, MCP, instructions) target the same overlay directory.
- Update `carry_on_the_tool_server` in `tddy-agent-launch/src/cli_agent_steps.rs` so specs using `McpSlot::OverlayDir` carry `tool_server_env` (`TDDY_*` variables) on the session's own `tddy-tools --mcp` registration just like `McpSlot::File`, and pass `session_id` into `SlotInputs` in `host_launch_slots.rs`.
- Declare `mcp`, `instructions.overlay_file`, `managed_workflow`, and `operator_notify` in `specs/antigravity.yaml`.

### What's Staying the Same
- Native tool withdrawal and orchestrator-mode `--settings` permissions / `PreToolUse` guard remain `n4`'s responsibility (`feature/agy-orchestrator/orchestrator-mode`).
- Claude, Cursor, Muse, OpenCode, and Warp launches remain unchanged.

## Impact Analysis

### Technical Impact
- **Packages**: `tddy-coding-agent-specs`, `tddy-agent-launch`, `tddy-session-lifecycle`.
- `wire_session_agent` in `tddy-agent-launch/src/cli_agent_steps.rs` carries an open complexity code issue (`complexity-cli-agent-steps-wire-session-agent.md`), so any new helper logic stays outside `wire_session_agent`.

### User Impact
- `antigravity-cli` sessions can run managed workflows (`managed_codebase: true`), call `tddy-tools --mcp` without 180s timeouts, and receive `tddy-tools notify` guidance (`operator_notify`).

## Implementation Plan
1. Add `McpFormat::AntigravityMcpJson`, `McpSlot::OverlayDir`, overlay instructions rendering, `SlotInputs::session_id`, and `--add-dir` deduplication in `tddy-coding-agent-specs`.
2. Thread `session_id` through `render_host_launch_slots` and enable `carry_on_the_tool_server` for `McpSlot::OverlayDir` in `tddy-agent-launch`.
3. Update `specs/antigravity.yaml` and verify managed-workflow start and resume acceptance tests.

## Acceptance Criteria
- [ ] `antigravity.yaml` renders `<workdir>/.tddy/agy/<session_id>/.agents/mcp_config.json` with `timeoutSeconds: -1` and `background: "always"` on wait tools.
- [ ] `append_system_prompt_file` renders `<workdir>/.tddy/agy/<session_id>/AGENTS.md` and emits `--add-dir <workdir>/.tddy/agy/<session_id>` once.
- [ ] `antigravity-cli` managed workflow start and resume pass `TDDY_SOCKET` / notify wiring to `tddy-tools --mcp` without leaking `TDDY_*` into `agy`'s own process environment.

## References
- [Managed Codebase Workflow](../ft/coder/managed-codebase-workflow.md)
- [Claude CLI Session](../ft/daemon/claude-cli-session.md)
