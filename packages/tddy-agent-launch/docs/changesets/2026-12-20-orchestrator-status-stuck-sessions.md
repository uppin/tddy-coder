# 2026-12-20 — Orchestrator prompt: status updates end with the stuck sessions

**Type:** Docs/prompt

- **Prompt** (`src/project_home_prompt.md`) — *End every periodic status update with the stuck sessions*: the
  last lines list each stuck or waiting session (name, what it waits on, since when), or one line saying none is.
- **Test** — `tests/project_home_prompt_activity_guidance.rs` pins the rule.

Cross-package record: [docs/dev/changesets](../../../../docs/dev/changesets/2026-12-20-orchestrator-status-stuck-sessions.md).
