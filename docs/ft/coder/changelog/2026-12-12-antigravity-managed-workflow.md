# 2026-12-12 — Antigravity managed workflow via per-session MCP and prompt overlay

**Type:** Feature · `#agy-orchestrator` 3/4, PR [#1215](https://github.com/uppin/tddy-coder/pull/1215)

`antigravity-cli` sessions (`specs/antigravity.yaml`) now declare `managed_workflow` and `operator_notify`, delivering the orchestration/notify system prompt via `<worktree>/.tddy/agy/<session_id>/AGENTS.md` and registering `tddy-tools --mcp` in `<worktree>/.tddy/agy/<session_id>/.agents/mcp_config.json` with `timeoutSeconds: -1` and `background: "always"` on `WaitSessionWatchEvents`, `WaitProjectNotifications`, and `WaitForTask`, loaded through a single deduplicated `--add-dir` flag with no `TDDY_*` leakage into `agy`'s own process environment.

- [Managed codebase workflow](../managed-codebase-workflow.md)
- [Coding agent specs](../../../packages/tddy-coding-agent-specs/docs/coding-agent-specs.md)
- [Agent launch module layout](../../../packages/tddy-agent-launch/docs/module-layout.md)
