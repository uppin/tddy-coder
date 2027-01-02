# 2027-01-02 — The daemon's composition of queue item state: a routing door per OS user

**Type:** Feature

`runtime/queue_sync.rs` (`#queue-truth` 4/12): `QueueSyncHost` builds, per OS user and once, the routing door
over the user's queues, its outbox (`<sessions base>/queue-sync-outbox.json`), its route notices on the bus
and a delivery loop that retries with `retry_delay` while anything waits; it gives the lifecycle subscriber
its recorders and serves what other daemons send (`RemoteSignalsApplier`). `runtime::mount` attaches the
handlers' routes after they exist. The module is listed in the endpoint set of `unbundle_endpoint`.
