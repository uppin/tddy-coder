# 2026-12-12 — Antigravity PreToolUse orchestrator guard

**Type:** Feature

`#agy-orchestrator` 4/4 ([#1217](https://github.com/uppin/tddy-coder/pull/1217)).

- Added `antigravity_guard::evaluate_antigravity_orchestrator_guard`, a pure policy for Antigravity `PreToolUse` payloads.
- It allows `call_mcp_tool` only for the `tddy-tools` server and `read_file` only under the `tddy-tools` MCP schema cache, with `..` traversal resolved before the check.
- Every other native tool — workspace reads, search, find, subagents, swarm, workflows, and foreign MCP servers — is denied with a reason that points at `tddy-tools`.

Pinned by `tests/antigravity_orchestrator_guard_acceptance.rs`. See [activity-service.md](../activity-service.md) and the [cross-package entry](../../../../docs/dev/changesets/2026-12-12-agy-orchestrator-orchestrator-mode.md).
