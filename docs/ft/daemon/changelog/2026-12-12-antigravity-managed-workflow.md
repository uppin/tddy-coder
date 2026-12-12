# 2026-12-12 — Antigravity managed workflow and overlay prompt delivery

**Type:** Feature · `#agy-orchestrator` 3/4, PR [#1215](https://github.com/uppin/tddy-coder/pull/1215)

Generic CLI spec launches now support `McpSlot::OverlayDir` (`McpFormat::AntigravityMcpJson`) and `InstructionsSlot::overlay_file` for agents without an `--append-system-prompt-file` flag, enabling `managed_workflow` and `operator_notify` for `antigravity-cli` (`specs/antigravity.yaml`).

- [Claude CLI session](../claude-cli-session.md)
- [Managed codebase workflow](../../coder/managed-codebase-workflow.md)
- [Coding agent specs](../../../packages/tddy-coding-agent-specs/docs/coding-agent-specs.md)
