# instrumentation-gap: the tonic local-socket listener records no RPC metrics

**Location:** `packages/tddy-daemon/src/local_socket_server.rs` — `serve_connection_uds`
**Category:** instrumentation-gap
**Detected:** 2026-12-06, `#bounds` 13/13 (#1145) green
**Status:** Open — blocked here, awaiting the operator's decision (see PR #1145 discussion; NOT
approved as a deferral)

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

**Deferred to the #bounds sweep node (operator 2026-12-05).** — *proposed, not approved; see status
above.* The sweep should decide the mechanism —
a tower `Layer` counting `/package.Service/Method` paths with the gRPC status code mapped into the
`code` label, or migrating the UDS listener onto the `tddy-rpc` engine — and instrument this listener
under `listeners::LOCAL_SOCKET`.

## Measurement history

| Run | Note |
|---|---|
| 2026-12-06 | #1145 (`#bounds` 13/13): web, desktop, LiveKit roster and agent sockets instrumented; local socket deferred with this record |
