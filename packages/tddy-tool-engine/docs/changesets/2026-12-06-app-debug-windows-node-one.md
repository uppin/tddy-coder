# 2026-12-06 — App debug tools — n1 `windows`

**Type:** Feature

The `app_debug_tools` family module: `app_debug_tool_defs()` (`AppDebugListWindows` first; later
`#app-debug` nodes add their tools here), `is_app_debug_tool`, `AppDebugCall` and
`execute_app_debug_tool` over the `AppDebugPort` seam. The engine owns the names and schemas only —
whether a session is offered the tools, and whether a call is served at all, is the daemon's gate
(`tddy-app-debug`), whose answer the port turns into the tool's result or its error message.

[README § App debug tools](../../README.md#app-debug-tools) · feature doc:
[app debug tools](../../../../docs/ft/coder/app-debug-tools.md).
