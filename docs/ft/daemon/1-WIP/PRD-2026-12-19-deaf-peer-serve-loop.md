# PRD — The RPC participant keeps serving when a peer leaves

**Date**: 2026-12-19
**PRD Type**: Bug Fix
**Streak**: `#deaf-peer` 2/5 (standalone)

## Affected features

- [livekit-peer-discovery.md](../livekit-peer-discovery.md) — the daemon's RPC participant in the common room
- [../coder/rpc-multi-transport.md](../../coder/rpc-multi-transport.md) — `ServerEngine` peer teardown

## Summary

2026-12-12: when `mantas-udoo-ros` (the SFU host) rebooted, this Mac's RPC participant went deaf for
the rest of the process's life. Its serve loop awaited the departed peer's teardown inline, the
teardown awaited every aborted forward with no bound, one forward never finished (stuck in a
blocking call a tokio abort cannot reach), so `DataReceived` was never read again. Nothing logged
that the loop had stopped.

## Proposed changes

- **Teardown never blocks the loop.** On `ParticipantDisconnected` the loop only *detaches* the
  peer's state from the engine (map removals), then a spawned task aborts and awaits the detached
  forwards **within 5 s**. A forward still running at the bound is left behind with a warning that
  names it (`service/method`). A peer that reconnects under the same identity keeps the forwards it
  opened after the detach.
- **A watchdog reports a stalled loop.** When one event has been in hand longer than 10 s, a warning
  names the event kind, how long it has been held and how many events are queued behind it.

**Stays the same:** what teardown releases, and that nothing is published to a departed peer.

## Acceptance criteria

- [ ] A departed peer's forward that ignores its abort does not hold teardown past the bound, and the warning names it
- [ ] The engine answers the next call while that forward is still stuck
- [ ] A peer that reconnects keeps the forwards it opened after it was detached
- [ ] An event held past the stall threshold is reported with its kind and backlog; prompt events and a quiet loop report nothing
