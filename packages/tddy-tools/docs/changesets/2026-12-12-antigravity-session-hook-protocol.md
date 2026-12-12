# 2026-12-12 — Antigravity --protocol antigravity stdout for session-hook

**Type:** Feature

`#agy-orchestrator` 1/4 ([#1213](https://github.com/uppin/tddy-coder/pull/1213)).

- Added `HookProtocol` (`--protocol claude|antigravity`) to `SessionHookArgs` and `antigravity_hook_response_json` in `session_hook.rs`, emitting `{"decision":"allow"}` for `PreToolUse` and `{}` for all other events, including on fail-quiet errors.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-12-agy-orchestrator-hooks-and-activity.md).
