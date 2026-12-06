# instrumentation-gap: the tonic local-socket listener records no RPC metrics

**Location:** `packages/tddy-daemon/src/local_socket_server.rs` — `serve_connection_uds`
**Category:** instrumentation-gap
**Detected:** 2026-12-06, `#bounds` 13/13 (#1145) green
**Status:** Resolved in this PR (#1145) — operator-approved 2026-12-06

The changeset's contract instruments every serving path with the `listener` label: web (`server.rs`
`rpc_service_for`), Desktop (`tddy-desktop` `lib.rs`), the LiveKit roster
(`common_room_supervisor::serve_rpc_participant_until_shutdown`) and the agent-tool sockets
(`tddy-daemon-kernel::agent_tool_sockets::serve`) are wrapped with
`tddy_rpc::InstrumentedRpcService` in #1145. The local Unix-socket listener was planned the same way
(`spawn_local_socket_server`, `listeners::LOCAL_SOCKET`), but its serving shape does not fit that
seam: it is a raw tonic `Server` over thirteen generated `*ServiceServer`s
(`tddy_service::proto::*TonicAdapter`), not a `tddy_rpc::RpcService` roster — the generated adapters
live in `tddy-service/src/gen`, and wrapping them would mean editing generated code or building a
second instrumentation mechanism.

**Resolved in this PR (operator-approved 2026-12-06):** `tddy-daemon/src/metrics_grpc.rs` adds the
missing mechanism as a new module — a tower `Layer` the tonic `Server` wears, recording every call
under `listeners::LOCAL_SOCKET` through the same `DaemonMetrics::rpc_completed` the instrumented
engine uses. The `code` label comes from the `grpc-status` header of a trailers-only refusal or the
response trailers, read when the body ends; a stream that ends without trailers is recorded
`unknown` and a body dropped before a status arrived is recorded `cancelled` — never success, and
never twice. Five in-memory tests cover the shapes
(`packages/tddy-daemon/tests/metrics_grpc_counting.rs`).

The changeset's contract instruments every serving path with the `listener` label: web (`server.rs`
`rpc_service_for`), Desktop (`tddy-desktop` `lib.rs`), the LiveKit roster
(`common_room_supervisor::serve_rpc_participant_until_shutdown`) and the agent-tool sockets
(`tddy-daemon-kernel::agent_tool_sockets::serve`) are wrapped with
`tddy_rpc::InstrumentedRpcService` in #1145. The local Unix-socket listener was planned the same way
(`spawn_local_socket_server`, `listeners::LOCAL_SOCKET`), but its serving shape does not fit that
seam: it is a raw tonic `Server` over thirteen generated `*ServiceServer`s
(`tddy_service::proto::*TonicAdapter`), not a `tddy_rpc::RpcService` roster — the generated adapters
live in `tddy-service/src/gen`, and wrapping them would mean editing generated code or building a
second instrumentation mechanism (a tower layer that reads the gRPC status from response trailers,
which for streaming calls arrive only after the body ends).

What the daemon has instead, after #1145: the registry exists with the store on even with no
`metrics:` listener (`daemon_metrics_for`), so the moment the local-socket path is instrumented the
counters are already being recorded into the store by `DaemonMetricsSource`.

**Resolved here (operator-approved 2026-12-06), not deferred:** the tower `Layer` described below is
this PR's mechanism — the sweep inherits only the maintenance of it.

## Measurement history

| Run | Note |
|---|---|
| 2026-12-06 | #1145 (`#bounds` 13/13): web, desktop, LiveKit roster and agent sockets instrumented; local socket deferred with this record |
| 2026-12-06 | #1145, same day: the operator approved building the tower layer here; the local socket is instrumented and this record is resolved in the PR |
