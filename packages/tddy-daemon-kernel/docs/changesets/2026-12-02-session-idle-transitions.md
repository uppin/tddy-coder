# 2026-12-02 — Session idle/active transitions; the project-home idle reaper removed

**Type:** Feature · **PR:** #1096 (`#automations` 1/4)

`SessionNotificationSource::{BecameIdle, BecameActive}` and `reaches_the_operator`; `ProjectHomeConfig::idle_stop_secs` is a retired `Option<u64>`, and `DaemonConfig::retired_key_warnings()` names it.

Cross-package account: [docs/dev/changesets/2026-12-02-session-idle-transitions.md](../../../../docs/dev/changesets/2026-12-02-session-idle-transitions.md).
