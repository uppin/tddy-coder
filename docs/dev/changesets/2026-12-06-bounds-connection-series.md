# 2026-12-06 — LiveKit reconnects and RPC rates on every listener are counted and recorded

**Type:** Feature
**Streak:** `#bounds` n13 of 13 · PR #1145 · base `master` (n12 #1144 merged; repointed 2026-12-06)

The daemon now counts, in one registry per runtime, what the 2026-12-04 Desktop incident could only
be recovered from by grepping logs: LiveKit reconnect phases (`tddy_livekit_reconnects_total{room,phase}`),
join attempts (`tddy_livekit_joins_total{room,result}`), failed publishes
(`tddy_livekit_publish_failures_total{topic}`), `set_metadata` rounds that overrun their budget
(`tddy_livekit_set_metadata_timeouts_total{room}`) and the rooms currently open
(`tddy_livekit_rooms_connected`). `room` is the room **kind** — `common`, `session`, `terminal` —
never a room name, so the label set stays bounded.

`tddy_rpc_requests_total` and the duration histogram gain the `listener` label, and every serving
path is instrumented: the web listener, Tddy Desktop's in-process service, the common room's RPC
participant, the agent-tool sockets and the local Unix socket. The local socket is a raw tonic
`Server` over thirteen generated adapters rather than an `RpcService` roster, so it is counted by a
new tower layer (`tddy-daemon/src/metrics_grpc.rs`) instead of `InstrumentedRpcService` — the same
`DaemonMetrics::rpc_completed` recording, the code read from the `grpc-status` header of a
trailers-only refusal or the response trailers at body end, a trailer-less end recorded `unknown`
and an abandoned body `cancelled`, exactly once per call (operator-approved 2026-12-06; five
in-memory tests in `tests/metrics_grpc_counting.rs`).

The registry exists whenever `metrics_store` is on even with no `metrics:` listener
(`daemon_metrics_for`), so a daemon that only records its history still records RPC rates and
LiveKit churn: `DaemonMetricsSource` feeds every counter and gauge of the registry into the store's
sampler, and n12's tools read them back like any other series.

Two decisions worth the record: counter families register under their stems because the exporter
appends `_total` itself — the previous registration exposed doubled names (`…_total_total`) that
substring assertions could not see, and the endpoint test now asserts the exact exposed names and
that no `_total_total` appears (orchestrator-approved 2026-12-06); and the OpenRooms counter is one
daemon-wide instance shared by the common room's surfaces and the session rooms, so the gauge reads
every room the daemon holds, not one surface's.

Scoped verification: the changeset's acceptance tests (tddy-metrics `connection_families`,
tddy-daemon-livekit `connection_counters`, tddy-metrics-store `daemon_metrics_source`, tddy-daemon
`metrics_endpoint_acceptance`) plus the layer's five counting tests and `tddy-rpc`'s instrumented
suite — green; clippy `-D warnings` clean on the seven touched packages. The file-length gate found
seven files at or over 500 production lines, three pushed over by this PR — all recorded in
`packages/*/docs/code-issues/` and deferred to the #bounds sweep node (operator 2026-12-05).
Documented in [daemon-settings § Prometheus metrics](../../ft/daemon/daemon-settings.md#prometheus-metrics),
[livekit-peer-discovery § Metrics](../../ft/daemon/livekit-peer-discovery.md#metrics) and
[session-room § Activity](../../ft/daemon/session-room.md#activity).
