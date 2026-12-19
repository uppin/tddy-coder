# Peer teardown and the loop watchdog

**Status:** Current

A server that serves several peers from one event loop must keep reading when one of them leaves,
even if a call that peer opened is stuck. Two pieces of `tddy-rpc` make that hold: a peer's teardown
is split so the loop only does the cheap half, and a watchdog reports a loop that is holding one
event too long.

## Peer teardown in two steps

`ServerEngine` keeps per-peer state: bidi sessions (`active_bidi_sessions`), pending multi-message
calls, and the handles of the forwards it spawned for the peer's calls (`PeerForwards`, each stored
with a `service/method` label).

| Step | Call | Does |
|---|---|---|
| 1. Detach | `ServerEngine::detach_peer(peer) -> PeerTeardown` | Map removals only: drops the peer's bidi sessions (closing their inputs) and pending multi-message calls, and takes the peer's forward handles out of `PeerForwards`. Never awaits a forward, so it is safe on a serve loop. |
| 2. Finish | `PeerTeardown::finish(within) -> Vec<String>` | Aborts every detached forward and awaits them together under one `timeout(within)`. Returns the labels of forwards still running at the bound and logs a warning naming each (`service/method`). |

`PEER_TEARDOWN_BOUND` is 5 s, the bound a serve loop passes to `finish`.

`on_peer_disconnected(peer)` is both steps inline (`detach_peer(..).await.finish(PEER_TEARDOWN_BOUND).await`),
for callers that are not a serve loop.

**Reconnect-safe.** Detach removes only the handles present when it ran. A peer that reconnects under
the same identity and opens new forwards before a spawned `finish` completes keeps them: the late
`finish` aborts the old handles only.

**A stuck forward is leaked with a warning.** A tokio abort cannot land in a blocking call, so a
forward inside one never ends. `finish` waits through `JoinSet` waiter tasks, so the bound holds
whatever the forwards do; dropping the waiters drops no forward. Waiting for such a forward is
the defect this design removes.

A consequence: after `on_peer_disconnected` returns, a forward an abort could not reach may still
be running and may still publish. It is named in the warning.

## Loop watchdog

`tddy_rpc::loop_watchdog` reports a loop that holds one event past a threshold, with the events
queued behind it.

- `watch_loop(name, events, stall_after, report) -> (events, Arc<LoopWatchdog>)` puts a counting pump
  between the event source and the loop (delivered versus taken, which is how the backlog is known
  when the loop owns the source's receiver) and starts a ticker. The loop reads the returned
  receiver.
- `LoopWatchdog::begin(event_kind) -> BusyGuard` marks an event in hand; dropping the guard clears it.
- The ticker calls `report(LoopStall { loop_name, event_kind, busy_for, queued_behind })` once per
  held event when `busy_for >= stall_after`.
- `SERVE_LOOP_STALL_AFTER` is 10 s; `log_stall` is the default report (a `warn!` with all four fields).
- A quiet loop is not a stalled one: no event in hand means nothing is reported, however long the
  source is silent. The pump and ticker hold a `Weak` to the watchdog and end with it. Time is
  `tokio::time::Instant`, so tests drive it with paused time.

## Tests

| Suite | Covers |
|---|---|
| `tests/server_engine_peer_teardown_bound.rs` | a forward that ignores its abort not holding teardown past the bound and being named; the engine answering the next call meanwhile; a reconnected peer keeping its new forwards |
| `tests/server_engine_peer_disconnect.rs` | `on_peer_disconnected` releasing the peer's sessions |
| `tests/loop_watchdog.rs` | a held event reported with its kind and backlog; prompt events and a quiet loop reporting nothing |

## Related

- [Request transport](request-transport.md)
- [LiveKit participant serve loop](../../tddy-livekit/docs/serve-loop.md) — the loop that uses both
- [Daemon: LiveKit peer discovery](../../../docs/ft/daemon/livekit-peer-discovery.md)
- [changesets/](./changesets/)
