# 2026-11-30 — The project handler serves the pending-waits RPCs

**Type:** Feature

`ProjectRpcHandler` implements `ListPendingWaits` and `CancelPendingWait` over the host's session
watches (a `None` store is a `failed_precondition`, as on a host that keeps no watches): the
listing is the project's pending waits filtered to the caller's OS user, the cancel ends the wait
`cancelled_by_user` recording that user, and a `WaitStopRefusal` is a `failed_precondition`.
