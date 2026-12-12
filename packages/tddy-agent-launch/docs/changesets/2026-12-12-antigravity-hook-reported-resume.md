# 2026-12-12 — Antigravity overlay git-exclude and HookReported conversation resume

**Type:** Feature

`#agy-orchestrator` 1/4 ([#1213](https://github.com/uppin/tddy-coder/pull/1213)).

- Added `LaunchConversation::HookReported(Option<String>)` in `cli_agent_steps/conversation.rs`, reading the latest recorded id from `agent_conversations` on resume (falling back to `--continue` when unrecorded) and binding `conversation_id` in `harness_from_spec::HarnessLaunch`.
- Extended `session_hooks_worktree.rs` to git-exclude `/.tddy/agy/` alongside `/.tddy/hooks/` on both local and remote target checkouts.

See [module-layout.md](../module-layout.md) and the [cross-package entry](../../../../docs/dev/changesets/2026-12-12-agy-orchestrator-hooks-and-activity.md).
