# 2026-12-02 — Session idle/active transitions; the project-home idle reaper removed

**Type:** Feature · **PR:** #1096 (`#automations` 1/4)

`idle_transitions` (the active/idle predicate and `transition`); `report_session_status` publishes `BecameIdle` / `BecameActive` after the status notification; `WatchKind::{BecameIdle, BecameActive}`; the project log keeps both sources; the drawer relay and `ReadProjectNotifications` ask `reaches_the_operator`.

Cross-package account: [docs/dev/changesets/2026-12-02-session-idle-transitions.md](../../../../docs/dev/changesets/2026-12-02-session-idle-transitions.md).
