# One stuck LiveKit room no longer holds back every other room's broadcasts - PRD

**Date**: 2026-12-04
**PRD Type**: Bug Fix
**Streak**: `#bounds` 12/14 (`feature/bounds/room-outbox`)

## Affected Features

- [docs/ft/daemon/session-agent-roster.md](../session-agent-roster.md) — roster broadcasts
- [docs/ft/daemon/session-room.md](../session-room.md) — session room publishers on connection loss
- [docs/ft/daemon/livekit-peer-discovery.md](../livekit-peer-discovery.md) — the common room's tasks on shutdown

## Summary

The daemon's roster broadcasts go through a **per-room outbox** instead of one process-wide unbounded
channel drained serially. Each room has its own drain, so a room whose publishes stall delays only
itself. Each (room, topic) holds at most the **latest** unsent frame — a newer roster replaces an older
unsent one, because a roster is a snapshot. A session room whose connection is lost deregisters its
publishers and drops its outbox. A `RunningCommonRoom` that is dropped (Desktop quit, reconfigure)
aborts its discovery and participant tasks and closes its room. Outbox depth and coalesced frames are
visible limits.

## Background

`agent_room_ports.rs` queues every `QueuedBroadcast` on one `unbounded_channel` with one drain awaiting
a publisher that can take ≥15 s per failing frame; `RoomBroadcast::publish` returns `Ok` at once, so the
queue — each item holding an `Arc` to a dead participant — grows without bound while sessions keep
publishing. Session rooms never rejoin (`TODO: rejoin instead`) yet keep their publishers registered.
At Desktop quit the common room's tasks are detached, not aborted.

## Proposed Changes

### What's Changing

- `tddy-daemon-livekit`: `RoomOutbox` (per-room drain, latest-wins slot per topic); `RoomBroadcast`
  publishes into it; session room close / connection loss deregisters; `RunningCommonRoom` drop
  aborts and closes.

### What's Staying the Same

- Topics, payloads and the 8 KiB broadcast limit; session rooms still do not rejoin (out of scope).

## Impact Analysis

### Technical Impact

`tddy-daemon-livekit` (+ `tddy-limits`), on livekit 0.12.2 (n2). Concurrency-sensitive; tested with
publisher doubles and paused time.

### User Impact

Roster updates in healthy rooms stay prompt while another room is stuck.

## Implementation Plan

One PR: outbox, its adoption by `RoomBroadcast`, deregistration, common-room drop.

## Acceptance Criteria

- [ ] While one room's publisher is stalled, another room's broadcast is delivered without waiting for it.
- [ ] Two rosters published to a stalled room deliver only the newer one when it recovers.
- [ ] A session room that lost its connection holds no outbox and its publishers are released.
- [ ] Dropping a running common room stops its discovery and participant tasks and closes the room.
- [ ] Outbox depth and coalesced frames read on their limits.

## References

- `docs/dev/1-WIP/2026-12-04-bounds-room-outbox.md` (changeset)
