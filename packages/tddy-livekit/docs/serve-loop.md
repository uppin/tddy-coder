# The participant's serve loop

**Status:** Current

`LiveKitParticipant::run` (`src/participant/serve.rs`) reads the room's events one at a time and
dispatches them to the [`ServerEngine`](../../tddy-rpc/docs/request-transport.md). It must keep
reading: while it is inside one event, no `DataReceived` is served.

- **Watched.** `run` reads events through `watch_loop("rpc-serve", …)` (`watch_events` swaps the
  participant's receiver for the watched one) and holds a `BusyGuard` per event, named by
  `event_kind`. An event held longer than `SERVE_LOOP_STALL_AFTER` (10 s) is logged once with its
  kind and the events queued behind it.
- **Disconnects.** On `ParticipantDisconnected` the loop detaches the peer on the loop
  (`ServerEngine::detach_peer`, map removals only) and spawns `finish(PEER_TEARDOWN_BOUND)`; it never
  awaits a forward. A peer that reconnects under the same identity keeps the forwards it opens after
  the detach.

See [Peer teardown and the loop watchdog](../../tddy-rpc/docs/peer-teardown-and-loop-watchdog.md) for
the semantics. The wiring has no dedicated test; the LiveKit compat suite covers it.
