# 2026-12-12 — Antigravity camelCase tool payloads and HookReported conversation recording

**Type:** Feature

`#agy-orchestrator` 1/4 ([#1213](https://github.com/uppin/tddy-coder/pull/1213)).

- Extended `hook_request::agent_activity_request` (with extracted `extract_tool_fields`, `parse_cursor_tool_output`, and `resolve_tool_error` helpers) to parse Antigravity's `toolCall: { id, name, args }`, `result`, and top-level `error`.
- Extended `service/conversation_rotation.rs` (`follow_hook_reported_conversation`, `record_hook_reported_conversation`) to persist `ConversationSlot::HookReported` conversation IDs into `.session.yaml` `agent_conversations`.

See [activity-service.md](../activity-service.md) and the [cross-package entry](../../../../docs/dev/changesets/2026-12-12-agy-orchestrator-hooks-and-activity.md).
