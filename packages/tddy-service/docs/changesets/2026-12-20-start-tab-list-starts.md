# 2026-12-20 — The session list carries starts

**Type:** Feature

`session.proto` gains the start surface: `SessionStartState`, `SessionStartEntry`,
`SessionStartRemoved`, `include_starts` on `ListSessionsRequest` and `WatchSessionsRequest`,
`starts` on `ListSessionsResponse` and `SessionListSnapshot`, the `start_upsert` and
`start_removed` events, and the `DismissSessionStart` RPC. The behaviour is described in
[watch-sessions.md](../watch-sessions.md) § Starts in the list. `DismissSessionStart` is
registered in the residual-methods list in `tests/unbundle_service_split.rs`.
Cross-package record: [start-tab list-starts](../../../../docs/dev/changesets/2026-12-20-start-tab-list-starts.md).
