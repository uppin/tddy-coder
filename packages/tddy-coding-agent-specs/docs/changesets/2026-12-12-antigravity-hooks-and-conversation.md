# 2026-12-12 — Antigravity hooks adapter, HookReported conversation slot, and slots::render extraction

**Type:** Feature

`#agy-orchestrator` 1/4 ([#1213](https://github.com/uppin/tddy-coder/pull/1213)).

- Added `AntigravityHooksJson` (`antigravity-hooks-json`) in `slots/hooks.rs`, writing `<workdir>/.tddy/agy/<session_id>/.agents/hooks.json` and emitting `--add-dir <workdir>/.tddy/agy/<session_id>` via `file_load_args`.
- Added `ConversationSlot::HookReported { hook, id_field }` in `slots/conversation.rs` and `validate_conversation_slot` in `spec.rs`.
- Updated `specs/antigravity.yaml` with `hooks: { adapter: antigravity-hooks-json }`, `conversation: { kind: hook_reported, hook: SessionStart, id_field: conversationId }`, `capabilities: [hooks]`, `model_report` (`modelName` on `SessionStart`), `activity` (`lastUserInput` on `SessionStart`), and `--conversation {conversation_id}` / `--continue` resume argv.
- Extracted `render_mcp_slot` in `slots/mod.rs`, reducing `slots::render` from 66 → 49 lines (threshold 60; CRAP 16.0) and closing `code-issues/complexity-slots-mod-render.md`.

See [coding-agent-specs.md](../coding-agent-specs.md) and the [cross-package entry](../../../../docs/dev/changesets/2026-12-12-agy-orchestrator-hooks-and-activity.md).
