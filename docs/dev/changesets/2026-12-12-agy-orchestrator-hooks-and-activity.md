# 2026-12-12 — Antigravity CLI lifecycle hooks, camelCase activity and conversation-id resume

**Type:** Feature
**PR:** [#1213](https://github.com/uppin/tddy-coder/pull/1213) (`#agy-orchestrator` 1/4)
**Scope:** `tddy-agent-backend`, `tddy-coding-agent-specs`, `tddy-changeset`, `tddy-session-activity`, `tddy-tools`, `tddy-tools-cli`, `tddy-agent-launch`, `tddy-session-lifecycle`

Adds lifecycle hook wiring, camelCase protojson parsing and stdout responses, live model reporting, and `SessionStart`-reported conversation-ID resume for `antigravity-cli` (`specs/antigravity.yaml`):

- **`tddy-agent-backend::antigravity_hooks`**: builds per-session overlay hooks at `<workdir>/.tddy/agy/<session_id>/.agents/hooks.json` firing `tddy-tools session-hook --protocol antigravity` for `SessionStart`, `PreToolUse`, `PostToolUse`, and `Stop` (overlay under `.tddy/agy/` keeps `<workdir>` first in `agy`'s alphabetical `workspacePaths` list so `cwd` stays in the worktree).
- **`tddy-coding-agent-specs`**: adds `AntigravityHooksJson` (`antigravity-hooks-json`, passing `--add-dir <workdir>/.tddy/agy/<session_id>`), `ConversationSlot::HookReported { hook, id_field }`, `spec.rs::validate_conversation_slot`, and `specs/antigravity.yaml` updates (`capabilities: [hooks]`, `model_report` on `modelName`, `activity` on `hooks` with `lastUserInput`, `--conversation {conversation_id}` / `--continue` fallback).
- **`tddy-changeset` & `tddy-session-activity`**: adds camelCase aliases on `HookEvent` (`hookEventName`, `conversationId`, `notificationType`, `toolName`, `toolInput`), parses Antigravity `toolCall: { id, name, args }`, `result`, and `error` in `hook_request::agent_activity_request`, and records `HookReported` conversation IDs into `.session.yaml` `agent_conversations`.
- **`tddy-tools`**: adds `--protocol antigravity` (`HookProtocol::Antigravity`) to `session-hook`, emitting `{"decision":"allow"}` for `PreToolUse` and `{}` for other events, including on fail-quiet errors.
- **`tddy-agent-launch`**: git-excludes `/.tddy/agy/` in `session_hooks_worktree.rs` (local and remote) and binds `conversation_id` via `LaunchConversation::HookReported`.

Code issues closed: `packages/tddy-coding-agent-specs/docs/code-issues/complexity-slots-mod-render.md` — extracted `render_mcp_slot` beside `render_tool_slot` in `packages/tddy-coding-agent-specs/src/slots/mod.rs`, reducing `slots::render` from 66 → 49 lines (threshold 60; CRAP 16.0).

Backlog kept (`⚠ DURING`): `docs/dev/todo/2026-11-21-tmux-agent-keeps-hooks-of-an-exited-daemon.md` remains open (re-rendering `antigravity-hooks-json` on start and resume keeps live-socket freshness on relaunch, while cross-restart live tmux socket stability remains tracked there).

Shipped docs:
- [Coding agent specs](../../packages/tddy-coding-agent-specs/docs/coding-agent-specs.md)
- [Activity service](../../packages/tddy-session-activity/docs/activity-service.md)
- [Agent launch module layout](../../packages/tddy-agent-launch/docs/module-layout.md)
- [tddy-agent-backend architecture](../../packages/tddy-agent-backend/docs/architecture.md)
