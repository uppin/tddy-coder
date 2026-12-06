# 2026-12-06 — The session's hosts roster feeds its Work Queue pane

**Type:** Feature

`useHostRoster(sessionId, daemonInstanceId)` — the session's hosts roster for the Work Queue
pane: `HostService.WatchHostRoster` on the daemon that holds the session (`daemonInstanceId`,
else the selected daemon), kept as the stream delivers it (each event carries the whole roster;
the hook holds only what arrived), the add / remove / start / stop / extend / cancel-shutdown
actions, and the add picker's candidates from `ListKnownHosts` / `ListDerivedHosts` minus the
hosts already on the roster. Because the LiveKit transport keeps an abandoned stream delivering
(the cancellation-surface gap), each event is dropped unless it comes from the subscription still
open. A failed watch or action is reported through `error`, not held. `SessionWorkQueueTab`
mounts the roster first in the pane, above pending waits, automations and the work items, with
`TaskLogView` answering `renderTaskOutput` for a running start/stop.

Feature: [docs/ft/web/session-drawer.md § Work queue sidebar](../../../docs/ft/web/session-drawer.md#work-queue-sidebar).
