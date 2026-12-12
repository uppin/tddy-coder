# 2026-12-12 — Antigravity CLI lifecycle hooks, camelCase activity and conversation-ID resume

**Type:** Feature · `#agy-orchestrator` 1/4, PR [#1213](https://github.com/uppin/tddy-coder/pull/1213)

`antigravity-cli` sessions (`specs/antigravity.yaml`) now wire lifecycle hooks via a per-session overlay at `<worktree>/.tddy/agy/<session_id>/.agents/hooks.json` passed through `--add-dir` (with `/.tddy/agy/` git-excluded), parse Antigravity's camelCase protojson hook payloads (`hookEventName`, `conversationId`, `modelName`, `toolCall`, `result`, `error`), emit valid protojson stdout via `tddy-tools session-hook --protocol antigravity`, track live model updates, and record the `SessionStart`-reported `conversationId` in `.session.yaml` `agent_conversations` for `--conversation <id>` resume (falling back to `--continue` when absent).

- [Coding agent specs](../../../packages/tddy-coding-agent-specs/docs/coding-agent-specs.md)
- [Activity service](../../../packages/tddy-session-activity/docs/activity-service.md)
- [Agent launch module layout](../../../packages/tddy-agent-launch/docs/module-layout.md)
