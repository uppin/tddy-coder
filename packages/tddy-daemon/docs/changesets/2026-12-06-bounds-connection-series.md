# 2026-12-06 — The registry outlives the listener, and the local socket is counted

**Type:** Feature

`daemon_metrics_for` builds the runtime's registry whenever `metrics_store` is on even with no
`metrics:` listener — a store with no registry would have nothing to record — and the store's
sampler gains `DaemonMetricsSource` over it. The local Unix socket's gRPC calls are counted by a
new tower layer (`metrics_grpc.rs`): the same `rpc_completed` recording under `listeners::LOCAL_SOCKET`,
the code read from the `grpc-status` header of a trailers-only refusal or the response trailers at
body end; a stream that ends without trailers is recorded `unknown`, an abandoned body `cancelled`,
and every call is recorded exactly once. The web listener keeps its existing `web` instrumentation.
