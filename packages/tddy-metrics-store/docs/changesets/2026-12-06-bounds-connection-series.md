# 2026-12-06 — The store records the daemon's own counters

**Type:** Feature

`DaemonMetricsSource` maps every `MetricSample` of the daemon's registry into a store `Sample`
(labels into the `BTreeMap`, `SeriesKind::Counter` for `*_total`, unit `count`), and the daemon's
sampler gains it as an extra source (`MetricsSampler::with_source`) — so the recorded history holds
RPC calls per listener, LiveKit reconnects, joins, publish failures, `set_metadata` timeouts, rooms
connected and session counts, readable through n12's metrics tools. No schema change.
