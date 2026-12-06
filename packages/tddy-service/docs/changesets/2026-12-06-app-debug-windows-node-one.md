# 2026-12-06 — App debug tools — n1 `windows`

**Type:** Feature

`proto/app_debug.proto` — `app_debug.AppDebugService`: `AttachWindow` (a signed-in page attaches
itself; the target is attested by the transport, and the stream carries `Availability` frames),
`SetSessionGrant`, `ListSessionGrants` and `ListAuditEntries`. Every method refuses a token
carrying the agent principal — the first RPCs outside token renewal to do so. `daemon_config.proto`
gains the `app_debug_tools` section (`DaemonSettings.app_debug_tools`, `GetConfigResponse.app_debug_tools`
with the eligibility status).

Feature doc: [app debug tools](../../../../docs/ft/coder/app-debug-tools.md) · gate:
[tddy-app-debug](../../tddy-app-debug/docs/architecture.md).
