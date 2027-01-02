# 2027-01-02 — Give queue sync its own proto service

**Category:** Deferred from `#queue-truth` 4/12
**Source:** `cross-host-sync` changeset (PR #1700)

The item state a session sends to a queue on another daemon rides `ExecuteTool` under an internal name
(`tddy.queue.ApplyItemSignals`, `tddy-changeset-format`'s `queue_sync_wire`), served beside the
notification relay's two names in `tddy-daemon-rpc`'s `exec_tool/queue_sync.rs`. The planned shape was a
`WorkQueueSyncService.ApplyItemSignals` proto service (`work_queue_sync.proto`), with a typed request and
response.

**Why deferred:** a proto service needs its generated TypeScript in two packages
(`scripts/generated-code.manifest`), the Rust service registration in `tddy-service-interface`'s build
passes and descriptors, a daemon service entry, and the peer transport's per-service wiring. The PR that
delivered the call was built and verified on a host that could run none of that. The internal name
gives the same direct, acknowledged, peer-only, token-checked call; what it lacks is a schema the
toolchain checks and a service listing that names it.

**What would close it:** add `work_queue_sync.proto` (`ApplyItemSignals` with the fields of
`ItemSignalsCall`, and `ItemSignalsAck`), register the service, serve it from `QueueSyncHost`'s
`RemoteSignalsApplier`, send through the peer forward at the service's coordinate, regenerate the
committed TypeScript with `scripts/generated-code.sh write`, and delete `APPLY_ITEM_SIGNALS`, its
serving arm in `notification_relay.rs`' `serve_relay_call`, and the `is_queue_sync_tool` checks.
