# The peer-discovery loop never replays missed ticks or stalls a runtime worker - PRD

**Date**: 2026-12-04
**PRD Type**: Bug Fix
**Streak**: `#bounds` 4/13 (`feature/bounds/discovery-tick`)

## Affected Features

- [docs/ft/daemon/livekit-peer-discovery.md](../livekit-peer-discovery.md) — the 500 ms sync tick

## Summary

The common-room discovery loop's 500 ms sync tick **skips** missed ticks instead of bursting them, so a
stall is followed by one sync, not dozens. An announcement from the codebase-connection watcher no longer
holds the tick until every notification subscriber has delivered — a subscriber delivering over a slow
network (the operator chat channel) could hold it for as long as the network took; the tick now waits at
most 250 ms and the delivery finishes in order in the background.

## Background

The 2026-12-04 Desktop log has `CommonRoomPeerRegistry: synced 1 remote daemon(s)` at a steady 2/s but
in bursts of 100–364 in one second: the tick uses `MissedTickBehavior::Burst` while the same branch
awaits `set_metadata` (≤ 5 s), and bursts that large mean 50–180 s stalls of the task's worker. The
analysis's "listeners never removed" suspicion is refuted: one loop, aborted on reconfigure.

## Proposed Changes

### What's Changing

- `tddy-daemon-livekit`: `MissedTickBehavior::Skip` on the sync tick.
- `tddy-session-activity`: `CodebaseConnectionWatcher::offer` waits at most 250 ms for delivery; an ordered
  delivery thread owned by the watcher finishes the rest.
- The host-registry snapshot write stays on the worker: it runs only on a real transition, and its code
  documents why it is not moved (ordering, no unbounded queue).

### What's Staying the Same

- Tick period, what a sync does, the `set_metadata` cadence.

## Impact Analysis

### Technical Impact

Two crates; concurrency-sensitive; tested with paused time and a current-thread runtime.

### User Impact

Peer presence and codebase-connection activity update without long freezes.

## Implementation Plan

One PR.

## Acceptance Criteria

- [ ] After a 6 s stall of the sync branch, the loop syncs once, not twelve times.
- [ ] With a notification subscriber that has not answered, a peer sighting returns to the discovery tick within 1 s.
- [ ] That announcement is still delivered, in order, once the subscriber answers.

## References

- `docs/dev/1-WIP/2026-12-04-bounds-discovery-tick.md` (changeset)
