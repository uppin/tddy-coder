# 2026-12-06 — LiveKit churn and RPC rates are counted on every listener

The daemon's Prometheus registry now counts LiveKit connection churn — reconnect phases, join
attempts, publish failures, `set_metadata` timeouts and the rooms currently open — and every RPC
the daemon answers carries the serving path it arrived on (`listener`): web, Tddy Desktop's
in-process service, the common room's RPC participant, the local Unix socket and the agent-tool
sockets. `room` labels are the room kind (`common`, `session`, `terminal`), never a room name.

The registry is built whenever the metrics store is on, listener or not, and the store's sampler
records the daemon's own counters each tick — so an orchestrator reading the history with the
metrics tools sees RPC rates and LiveKit reconnects over the last week without any scraping setup.
The local Unix socket's gRPC calls are counted by a tower layer over the tonic server, reading each
call's gRPC status from its response; a stream the client walks away from is recorded `cancelled`,
and a stream that ends without a status is recorded `unknown` — never as success.

See [Prometheus metrics](../daemon-settings.md#prometheus-metrics) for the families and labels,
[LiveKit peer discovery § Metrics](../livekit-peer-discovery.md#metrics) for the counting sites,
and [Session room § Activity](../session-room.md#activity) for the publish-failure and room-count
recording.
