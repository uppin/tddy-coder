# 2026-12-06 — n2 `logs`: the three log tools in `app_debug_tools`

**Type:** Feature

The `AppDebug*` family gains its n2 tools: `AppDebugReadLogs` (tail a window's captured lines from
a cursor), `AppDebugGetLogLevel` (the window's mask and namespaces seen) and `AppDebugSetLogLevel`
(set or reset the mask, `tddy:*` namespaces only, until reload). They join
`app_debug_tool_defs()` and `is_app_debug_tool`; dispatch is unchanged — the daemon's
`AppDebugPort::call` answers an admitted call, and the log questions ride the request pump
(`tddy-app-debug`).
