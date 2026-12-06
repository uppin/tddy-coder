# 2026-12-06 — App debug tools — n1 `windows`

**Type:** Feature

The **Debug tools** section on the daemon settings screen, rendered only when the daemon reports
eligible projects: the master toggle and the seeded project-URL list (shown while on, hidden but
kept in the config file while off), the URL field and **Add URL**, and the audit view — the latest
app-debug audit entries, read through `AppDebugService.ListAuditEntries` on mount and refreshed
after every successful save. A refused save (an agent's token, or turning the tools on with no
matching project) surfaces in the screen's save error slot. Settings doc:
[daemon-settings-screen.md § Debug tools](../daemon-settings-screen.md#debug-tools) · feature doc:
[app debug tools](../../../../docs/ft/coder/app-debug-tools.md).
