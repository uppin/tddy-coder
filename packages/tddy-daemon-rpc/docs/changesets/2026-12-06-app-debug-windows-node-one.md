# 2026-12-06 — App debug tools — n1 `windows`

**Type:** Feature

The `AppDebug*` tools served through the exec-tool handler (`exec_tool/app_debug.rs`): the
attached `tddy-app-debug` gate decides once, ahead of the port, so a refusal reaches the caller as
the RPC's own status with the class the gate gave it, and the admitted call is answered through
`AppDebugPort` (`ServedAppDebug`), which records the outcome under the admission's own audit id.
`offered_catalog` appends the app-debug defs when the gate offers the session the tools — the one
widening, so `list_exec_tools` itself gains no branch. An app-debug call addressed at another
daemon is refused before any peer forward, on `ExecuteTool` and on `StreamExecuteTool` alike, and
even an admitted call is never forwarded. A composition root that attached none (`RpcHandlers::attach_app_debug`)
offers nothing and serves nothing.

Feature doc: [app debug tools](../../../../docs/ft/coder/app-debug-tools.md) · gate:
[tddy-app-debug](../../tddy-app-debug/docs/architecture.md).
