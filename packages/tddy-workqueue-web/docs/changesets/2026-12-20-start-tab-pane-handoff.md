# 2026-12-20 — The PR-stack start dialog closes on hand-off and binds on success

**Type:** Feature
**PR:** [#1281](https://github.com/uppin/tddy-coder/pull/1281) (`#start-tab` 8/8)

`WorkQueueView.onChildStartHandedOff` closes the Start session dialog once its start has a
task; the node is kept so `onChildSessionStarted` still binds the work item to the session
once the handed-off start succeeds (`WorkQueueStartSessionHandOffAcceptance`, 2).
