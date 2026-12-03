# 2026-12-02 — Sessions report idle/active transitions as events; main is no longer auto-stopped

A session whose agent crosses between active (`Running`, `ExecutingTool`) and idle (any other status, or
none) now publishes `became_idle` / `became_active`, recorded in the project notification log and
available as two watch kinds. A session that comes up is idle and emits `became_idle`. The transitions
are machine signal and never reach the drawer, Telegram, Tddy Desktop or `ReadProjectNotifications`.

A project's main is no longer stopped for idleness. `project_home.idle_stop_secs` is retired: a config
carrying it loads, the value is ignored, and the daemon logs one startup warning naming the key.
Stopping an idle session becomes an opt-in automation. The project-home auto-stop feature document is
retired.

See [Project concept § Session idle and active events](../project-concept.md#session-idle-and-active-events),
[Session notifications](../session-notifications.md) and [Daemon settings](../daemon-settings.md#retired-keys).
