# 2026-12-12 — Antigravity managed workflow acceptance test

**Type:** Feature

`#agy-orchestrator` 3/4 ([#1215](https://github.com/uppin/tddy-coder/pull/1215)).

- Added `tests/antigravity_managed_acceptance.rs` pinning managed-codebase `antigravity-cli` start and resume wiring `.agents/mcp_config.json`, `AGENTS.md`, and `.agents/hooks.json` under `<worktree>/.tddy/agy/<session_id>/` with one deduplicated `--add-dir` and no `TDDY_*` variables in `agy`'s own process environment.

See [test-suites.md](../test-suites.md) and the [cross-package entry](../../../../docs/dev/changesets/2026-12-12-agy-orchestrator-managed-workflow.md).
