# 2027-01-02 — A session on another host names its item by its session

**Type:** Feature

`queue_state_sync` (`#queue-truth` 4/12): `ChangesetItemResolver` is also a `RoutedItemResolver` — a session
started from an orchestrator on another host is written to that host's queue as the item `session:<id>` —
and `RouteNoticePublisher` publishes a failing or recovered route on the sessions whose writes wait.
