# 2026-11-30 — The Work queue pane shows the session's pending waits

**Type:** Feature

`SessionWorkQueueTab` mounts `PendingWaitsIndicator` at the top of the Work queue pane, polling
`ProjectService.ListPendingWaits` on the daemon that holds the session (`usePendingWaits`, every
5 s) and listing that orchestrator's own waits only; the cancel button calls
`ProjectService.CancelPendingWait`, and the held `WaitSessionWatchEvents` call the orchestrator is
in answers `stopped` with cause `cancelled_by_user`.
