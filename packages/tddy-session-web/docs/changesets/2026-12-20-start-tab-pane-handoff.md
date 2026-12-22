# 2026-12-20 — The pane and work-queue starts open their Progress tab on hand-off

**Type:** Feature
**PR:** [#1281](https://github.com/uppin/tddy-coder/pull/1281) (`#start-tab` 8/8)

`SessionMainPane.onStartHandedOff` and `SessionWorkQueueTab.onChildStartHandedOff` pass the
screen's hand-off handler to the pane and the work-queue dialog; the screen opens the start's
Progress tab and adds its row. `SessionStartView` shows the handing browser's per-attachment
materialising percents. `SessionStartProgressTabAcceptance.cy.tsx` (9) is the replacement for
the retired in-pane progress specs. Behaviour:
[session-drawer.md](../../../docs/ft/web/session-drawer.md) § Start progress.
