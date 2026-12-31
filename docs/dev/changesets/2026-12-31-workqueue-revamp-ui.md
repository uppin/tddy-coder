# 2026-12-31 — The Work Queue pane, revamped for phone screens

**Type:** Feature

The Work Queue pane fits a phone (Galaxy S3 360×640 up to iPhone 14 Pro Max 430×932, and the 440 px
desktop sidebar), iterated with the operator in Storybook (`WorkQueue/WorkQueuePane`). UI only.

- **One-line top bar** (`WorkQueueStatusBar`) replaces the stacked Hosts, pending-waits and Automations
  sections: an active / stopped hosts count (yellow while a host starts or stops), and the waits and
  Automations icons on the right, each opening its section in a hover-or-tap popover.
- **Rows**: the full title, wrapping, with the PR glued to its tail; a leading status icon (shape =
  task status, colour = session activity); the drag handle and a "⋯" menu at the row's end, the menu
  holding Propagate and Set status; a second line only when it has badges.
- **Queue toolbar**: "+ New task" and a "⋯" menu with the stack-relations toggle and Land waves.
- **Hidden by default**: finished tasks (Show finished at the tail; shown when nothing unfinished is
  left) and PR-stack relation brackets (hidden relations still bind their tasks).
- `renderSessionActivity(sessionId, paint)` replaces `renderSessionIndicator`; `tddy-session-web`'s
  `SessionIndicatorState` supplies the activity.

Durable reference: [session drawer § Work queue sidebar](../../ft/web/session-drawer.md#work-queue-sidebar),
[tddy-workqueue-web docs](../../../packages/tddy-workqueue-web/docs/README.md).
