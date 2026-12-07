# 2026-12-06 — n3 `eval-browser`: the `AppDebugEval` tool definition

**Type:** Feature

The `AppDebug*` family gains its n3 tool: `AppDebugEval` (`window_id`, `script` ≤ 16 KiB) —
evaluate a script in a dashboard window after the operator approves it there. It joins
`app_debug_tool_defs()` and `is_app_debug_tool`; dispatch is unchanged — the daemon's exec-tool
handler answers an admitted eval (`tddy-daemon-rpc` `exec_tool/app_debug_eval.rs`), riding n2's
request pump.
