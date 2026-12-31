# 2026-12-31 — Work Queue pane revamp: top bar, compact rows, menus

**Type:** Feature

New: `WorkQueueStatusBar`, `HoverPopover`, `hostsSummary`, `WorkItemStatusIcon` (`taskStatusOf`,
`SessionActivityDot`), `WorkQueueToolbar`, `OverflowMenu`, `WorkItemRowCta` (`WorkItemWaitingOn`),
`PendingWaitsList`. Changed: `WorkItemRow` (status icon in front, full wrapping title with the PR at
its tail, drag handle and "⋯" at the end, second line only when non-empty), `WorkItemStatusControl`
(a Set status list in the row's "⋯" menu), `landPropagate` (`PropagateMenuItem` + `PropagationNotice`),
`LandWaves` (a menu item), `WorkItemList` (Show finished at the tail, `showConnectors`),
`WorkQueueView` (toolbar, relations hidden by default), `renderSessionActivity` replacing
`renderSessionIndicator`.

Cross-package: [docs/dev/changesets/2026-12-31-workqueue-revamp-ui.md](../../../../docs/dev/changesets/2026-12-31-workqueue-revamp-ui.md).
