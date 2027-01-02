# 2027-01-02 — The call that carries item state to the daemon holding a queue

**Type:** Feature

`exec_tool/queue_sync.rs` (`#queue-truth` 4/12): `PeerQueueRoutes` sends, `serve_item_signals` answers the
internal name `tddy.queue.ApplyItemSignals`; `is_peer_only_tool` names the internal names no tool listing or
stream may carry. `RelayCredentials::call` takes the call's `args_json` already encoded. See
[architecture.md](../architecture.md).
