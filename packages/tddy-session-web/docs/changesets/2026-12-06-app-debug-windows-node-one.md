# 2026-12-06 — App debug tools — n1 `windows`

**Type:** Feature

`SessionDebugToolsSwitch` — the per-session **Debug tools** switch on a drawer row, rendered only
for an ordinary session (never an orchestrator or project-home session) of a project the Settings
URL list matches, and only while the tools are effectively on. Flipping it sends
`AppDebugService.SetSessionGrant`; the daemon refuses an agent's token and keeps the checkbox
reading what it actually holds; grants live in the daemon's memory, so every switch reads off
after a restart. Feature doc:
[app debug tools § The per-session switch](../../../../docs/ft/coder/app-debug-tools.md#the-per-session-switch-d1-d4).
