# Antigravity CLI Lifecycle Hooks, CamelCase Activity & Conversation-ID Resume (`n1`) — PRD

**Date**: 2026-12-11
**PRD Type**: Enhancement

## Affected Features

- **Primary Feature**: [Claude CLI Session](../ft/daemon/claude-cli-session.md) (spec-driven lifecycle hooks, conversation tracking, model report)
- **Related Feature 1**: [Agent Session Status](../ft/daemon/agent-session-status.md)
- **Related Feature 2**: [Session Agent Roster](../ft/daemon/session-agent-roster.md)

## Summary

Wire Antigravity CLI (`agy`) lifecycle hooks, camelCase protojson event parsing, and `SessionStart`-reported conversation-ID resume into `tddy-coder`, enabling real-time session status, tool-call activity tracking, live model tracking, and deterministic `--conversation <id>` resume for `antigravity-cli` sessions.

## Background

`specs/antigravity.yaml` currently declares `hooks: { adapter: unsupported }`, `capabilities: []`, and `conversation: worktree` (`--continue`), leaving `antigravity-cli` sessions without status updates, activity timelines, or conversation-ID tracking. Live probes of `agy` confirmed that per-session overlays at `<worktree>/.tddy/agy/<session_id>/` passed via `--add-dir` keep `cwd` pinned to `<worktree>` (because `<worktree>` sorts before `<worktree>/.tddy/...`), emit camelCase protojson on `SessionStart`, `PreToolUse`, `PostToolUse`, and `Stop`, and require valid protojson on stdout.

## Proposed Changes

### What's Changing
- Generate per-session `agy` `hooks.json` at `<worktree>/.tddy/agy/<session_id>/.agents/hooks.json` via a new `antigravity_hooks` builder and `antigravity-hooks-json` adapter (`--add-dir <worktree>/.tddy/agy/<session_id>`).
- Git-exclude `.tddy/agy/` in `session_hooks_worktree.rs` alongside `.tddy/hooks/`.
- Support camelCase `agy` hook payloads (`hookEventName`, `conversationId`, `modelName`, `toolCall: { id, name, args }`, `result`, `error`) in `tddy-changeset` (`HookEvent`) and `tddy-session-activity` (`hook_request.rs`), and add `--protocol antigravity` protojson stdout formatting (`{}` / `{"decision":"allow"}`) in `tddy-tools session-hook`.
- Add `ConversationSlot::HookReported` (`hook: SessionStart`, `id_field: conversationId`) so the daemon records `agy`'s minted `conversationId` in `agent_conversations` and resumes with `--conversation <id>` (falling back to `--continue` before an ID is recorded).
- Enable `hooks` capability, `model_report`, and `activity` hook defaults in `specs/antigravity.yaml`.
- Close `complexity-slots-mod-render.md` by extracting `render_mcp_slot` in `packages/tddy-coding-agent-specs/src/slots/mod.rs`.

### What's Staying the Same
- Claude, Cursor, Muse, OpenCode, and Warp hook and conversation behaviors remain unchanged.
- `agy` MCP server registration, system prompt overlay, and orchestrator mode are deferred to `n3` and `n4` (`feature/agy-orchestrator/managed-workflow` and `feature/agy-orchestrator/orchestrator-mode`).

## Impact Analysis

### Technical Impact
- **Packages**: `tddy-agent-backend`, `tddy-coding-agent-specs`, `tddy-changeset`, `tddy-session-activity`, `tddy-tools`, `tddy-agent-launch`, `tddy-session-lifecycle`.
- **Compatibility**: Unknown fields in `HookEvent` continue to be ignored; snake_case Claude and Cursor payloads stay unaffected.

### User Impact
- `antigravity-cli` sessions show live status (`Started`, `ExecutingTool`, `Done`), tool-call activity rows, model changes, and resume the exact conversation via `--conversation <id>`.

## Implementation Plan
1. Extract `render_mcp_slot` in `tddy-coding-agent-specs/src/slots/mod.rs` to resolve `complexity-slots-mod-render.md`.
2. Add `tddy-agent-backend::antigravity_hooks` and `antigravity-hooks-json` adapter in `tddy-coding-agent-specs`.
3. Add `ConversationSlot::HookReported` + daemon recording on `SessionStart` + `--conversation` template parameter binding.
4. Extend `HookEvent` / `hook_request.rs` / `tddy-tools session-hook` for camelCase protojson and `--protocol antigravity` stdout.
5. Update `specs/antigravity.yaml`, git-exclude `.tddy/agy/`, and verify unit + lifecycle acceptance tests.

## Acceptance Criteria
- [ ] `antigravity-hooks-json` renders `<worktree>/.tddy/agy/<session_id>/.agents/hooks.json` and `--add-dir <worktree>/.tddy/agy/<session_id>`.
- [ ] `tddy-tools session-hook --protocol antigravity` parses camelCase protojson (`SessionStart`, `PreToolUse`, `PostToolUse`, `Stop`) and emits valid protojson stdout (`{}` / `{"decision":"allow"}`).
- [ ] Daemon records `conversationId` from `SessionStart` and resumes `antigravity-cli` with `--conversation <id>` (falling back to `--continue` if unrecorded).
- [ ] `.tddy/agy/` is git-excluded in local and remote worktrees.
- [ ] `complexity-slots-mod-render.md` is closed (`render` under 60 lines).

## References
- [Agent Session Status](../ft/daemon/agent-session-status.md)
- [Claude CLI Session](../ft/daemon/claude-cli-session.md)
