# 2026-12-12 — Antigravity CLI lifecycle hooks builder

**Type:** Feature

`#agy-orchestrator` 1/4 ([#1213](https://github.com/uppin/tddy-coder/pull/1213)).

- Added `antigravity_hooks` (`ANTIGRAVITY_OVERLAY_ROOT`, `ANTIGRAVITY_HOOKS_RELPATH`, `ANTIGRAVITY_HOOK_EVENTS`, `antigravity_session_overlay_dir`, `antigravity_session_hooks_file`, `build_antigravity_hooks_settings`) and re-exported from `lib.rs`.
- Generates per-session `.agents/hooks.json` under `<workdir>/.tddy/agy/<session_id>/` calling `tddy-tools session-hook --protocol antigravity` for `SessionStart`, `PreToolUse`, `PostToolUse`, and `Stop`.

See [architecture](../architecture.md) and the [cross-package entry](../../../../docs/dev/changesets/2026-12-12-agy-orchestrator-hooks-and-activity.md).
