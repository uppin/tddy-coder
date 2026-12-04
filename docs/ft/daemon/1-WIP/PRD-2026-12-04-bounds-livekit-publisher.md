# A LiveKit connection that has ended stops costing anything - PRD

**Date**: 2026-12-04
**PRD Type**: Bug Fix
**Streak**: `#bounds` 11/14 (`feature/bounds/livekit-publisher`)

## Affected Features

- [docs/ft/coder/session-participant-rpc.md](../../coder/session-participant-rpc.md) — participant lifetime, chunked RPC
- [docs/ft/daemon/livekit-peer-discovery.md](../livekit-peer-discovery.md) — the shared RPC client factory

## Summary

In `tddy-livekit`, a connection that has ended releases what it held:

- a publish on an ended connection fails at once (`ConnectionEnded`) instead of 30 × 500 ms retries —
  retries remain only while the SDK is genuinely reconnecting;
- dropping a `LiveKitParticipant` (or its run ending) closes its `Room`, so the SDK's room task, engine
  and server-side presence go too;
- chunk reassembly is bounded: a message announcing more than a cap of chunks is refused, an incomplete
  message is evicted after a deadline, and a disconnected peer's reassembler is dropped;
- an `RpcClient`'s event loop ends when the last client is dropped, and the shared factory forgets rooms
  that are gone;
- the per-run metadata loops a participant spawns stop when its run ends.

Retrying publishes and pending reassemblies are visible limits.

## Background

814 `publish_data failed after 30 retries during reconnection` lines in the 2026-12-04 Desktop log.
`SharedPublisher` is never re-pointed after its connection ends, so every frame queued behind it pays
15 s of retries; the SDK's `Room` has no `Drop` and `tddy-livekit` never calls `close()`; reassemblers
are never pruned and trust the wire's `total_chunks`.

## Proposed Changes

### What's Changing

- `SharedPublisher` learns that its connection ended; `publish_data` fails fast then.
- `LiveKitParticipant` closes its room on drop / end of run.
- `ChunkReassembler`: chunk-count cap, incomplete-message deadline, per-peer pruning.
- `RpcClient` loop lifetime; `client_factory` registry pruning; `serve.rs` loops tied to the run.

### What's Staying the Same

- Chunk framing on the wire, the 60,000-byte frame budget, broadcast limits, the 256-frame queue.

## Impact Analysis

### Technical Impact

`tddy-livekit` only (+ `tddy-limits`), written against livekit 0.12.2 (n2). Unit tests over doubles;
one compat test for room close.

### User Impact

None visible; fewer stalls after a connection drops.

## Implementation Plan

One PR, one milestone per bullet above.

## Acceptance Criteria

- [ ] A publish after the connection ended fails at once with `ConnectionEnded`.
- [ ] A publish during a reconnect still succeeds once the connection is back.
- [ ] Dropping a participant takes it out of the room (the other side sees it leave).
- [ ] A message claiming more chunks than the cap is refused; an incomplete message is evicted after its deadline; a disconnected peer's partial messages are dropped.
- [ ] Dropping the last `RpcClient` of a room ends its event loop; the factory holds no entry for a dropped room.
- [ ] Retrying publishes and pending reassemblies read on their limits.

## References

- `docs/dev/1-WIP/2026-12-04-bounds-livekit-publisher.md` (changeset)
