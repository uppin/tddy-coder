# 2027-01-02 — Item state reaches a queue on another daemon: routed door, outbox, retry

**Type:** Feature

`RoutedStateSync`, `SyncOutbox`, `RemoteSignalsService`, `SessionKeyedDoor` and `RoutedLifecycleSync` in
`state_sync/`, the `sync_retry` and `sync_wire` rules in `tddy-work-queue-rules`, and the route ports in
`api/state_sync.rs` (`#queue-truth` 4/12). See [architecture.md](../architecture.md).
