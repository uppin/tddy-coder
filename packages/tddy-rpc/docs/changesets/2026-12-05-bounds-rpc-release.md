# 2026-12-05 — An abandoned RPC call or a closed connection releases everything it held

**Type:** Fix

`ClientEngine` prunes a pending entry whose unary future or server-stream receiver is dropped (via `Sender::is_closed` on registration and on `pending_calls`); a late reply for a pruned entry is ignored. `ServerEngine` aborts every spawned forward on drop. Pending calls and in-flight requests register as the `tddy-limits` limits `rpc.client.pending` and `rpc.server.in_flight`, process-wide by default and per-engine via `with_limits`. `PeerForwards` moved to `src/peer_forwards.rs`; final measurement: `src/server_engine.rs` is 467 production lines (534 before the move), `src/peer_forwards.rs` is 71 lines. (tddy-rpc)

This narrows the backlog entry "A dropped RPC call leaves its pending entry in the client engine" (`2026-11-07-rpc-dropped-call-leaves-pending-entry`): its drop-guard requirement is resolved here; the remaining question — what the daemon does about a request the remote already acted on (idempotency/reconcile) — stays open in that entry.
