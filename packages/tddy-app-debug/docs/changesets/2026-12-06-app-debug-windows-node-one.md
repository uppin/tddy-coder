# 2026-12-06 — App debug tools — n1 `windows`

**Type:** Feature

New crate: the gate every `AppDebug*` session tool passes — used both to offer the tools and to
serve them, so the two can never disagree — and everything that decision reads: `Eligibility`
(this daemon's own, live projects whose normalised `git_url` is in the Settings URL list,
`normalise_git_url` and the `ProjectSource` port), `SettingsHandle` (the live
`app_debug_tools:` section), `GrantStore` (per-session operator grants, in memory only),
`WindowRegistry` (attached dashboard windows whose target is attested by the transport),
`AppDebugGate` (`offers` / `decide` / `finish` / `windows_for`, conditions 1–7 of the gate),
`AuditLog` (daemon-owned, write-ahead, refuse-on-failure, rotated at startup on the daemon's
regular log retention), `CallerResolver`/`TokenCallerResolver` (the signed principal, which the
daemon's per-RPC resolver ignores) and `AppDebugServiceImpl` (`AttachWindow`, `SetSessionGrant`,
`ListSessionGrants`, `ListAuditEntries`, the `Availability` frame).

One `AppDebug` instance is shared three ways by the composition root: the exec-tool handler's
offered-catalog widening and app-debug arm, the settings service's section, and the
`app_debug.AppDebugService` entry.

[Architecture](../architecture.md) · feature doc:
[app debug tools](../../../../docs/ft/coder/app-debug-tools.md). Deferred restructuring:
[2026-12-06-app-debug-deferred-oversized-file-splits](../../../../docs/dev/todo/2026-12-06-app-debug-deferred-oversized-file-splits.md)
and the function-length deferrals recorded in
[the cross-package entry](../../../../docs/dev/changesets/2026-12-06-app-debug-windows-node-one.md).
