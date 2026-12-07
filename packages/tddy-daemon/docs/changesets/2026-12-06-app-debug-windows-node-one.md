# 2026-12-06 — App debug tools — n1 `windows`

**Type:** Feature

Wiring only. `runtime/mount_app_debug.rs` builds the daemon's one `tddy-app-debug` `AppDebug`
instance — the switch, the grants, the attached windows and the write-ahead audit trail — rotates
the audit at startup on `log.rotation.max_rotated` (5 without the key), attaches it to the RPC
handlers, keeps it for the settings service and mounts the `app_debug.AppDebugService` entry
beside the other families. The settings service carries the `app_debug_tools:` section both ways:
`GetConfig` reports the stored switch beside eligibility and effective state, and `UpdateConfig`
carrying the section is validated by `AppDebug::apply_settings` — an agent principal refused, a
switch-on with no matching project refused (`failed_precondition`, config file unchanged), what it
accepts audited and nothing persisted on a refusal. A daemon built without a way to authenticate
builds none of it: nothing is offered, nothing mounted, and the section is neither reported nor
accepted.

[daemon-endpoint.md § App debug tools](../daemon-endpoint.md#app-debug-tools) · gate:
[tddy-app-debug](../../tddy-app-debug/docs/architecture.md) · feature doc:
[app debug tools](../../../../docs/ft/coder/app-debug-tools.md).
