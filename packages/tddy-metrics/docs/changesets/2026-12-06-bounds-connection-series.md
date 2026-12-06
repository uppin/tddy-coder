# 2026-12-06 — The LiveKit families, the listener label and the samples snapshot

**Type:** Feature

Four new counter families — `tddy_livekit_reconnects_total{room,phase}`,
`tddy_livekit_joins_total{room,result}`, `tddy_livekit_publish_failures_total{topic}`,
`tddy_livekit_set_metadata_timeouts_total{room}` — fed by new `DaemonMetrics` methods; `room` is
the room kind, never a room name. `RpcCall` and the RPC families gain the `listener` label.
`DaemonMetrics::samples()` walks the registry's own counters and gauges (seen label sets tracked
per family) for the store's sampler. Counter families register under their stems: the exporter
appends `_total` itself, and the previous registration exposed doubled names no exact-name
assertion could pass. See
[Prometheus metrics](../../../ft/daemon/daemon-settings.md#prometheus-metrics).
