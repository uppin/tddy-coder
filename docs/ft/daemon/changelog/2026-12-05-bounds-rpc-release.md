# 2026-12-05 — An abandoned RPC call or a closed connection releases everything it held

An RPC call that is abandoned releases its bookkeeping: when a unary call's future or a server stream's receiver is dropped, the shared client engine forgets the pending entry, and a late reply for it is ignored. When a connection ends and its server engine is dropped, every in-flight request task it spawned is aborted instead of running on against a dead channel. Pending calls and in-flight requests are visible as the `rpc.client.pending` and `rpc.server.in_flight` limits.
