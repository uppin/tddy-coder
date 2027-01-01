# 2027-01-01 — The state door: signals written only on a change, announced once each

**Type:** Feature

`item_signals` in `tddy-work-queue-rules`, `StoreStateSync` and `QueueLifecycleSync` in `state_sync/`, and the
ports `QueueStateSync`, `QueueActivitySink`, `SessionItemResolver` and `SessionLifecycleRecorder` in
`api/state_sync.rs` (`#queue-truth` 1/12). See [architecture.md](../architecture.md).
