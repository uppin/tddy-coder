# The peer-discovery loop never replays missed ticks or stalls a runtime worker - PRD

**Date**: 2026-12-04
**PRD Type**: Bug Fix
**Streak**: `#bounds` 5/14 (`feature/bounds/discovery-tick`)

## Affected Features

- [docs/ft/daemon/livekit-peer-discovery.md](../livekit-peer-discovery.md) — the 500 ms sync tick

## Summary

The common-room discovery loop's 500 ms sync tick **skips** missed ticks instead of bursting them, so a
stall is followed by one sync, not dozens. The two things the tick reaches that block a runtime worker
stop doing so: `CodebaseConnectionWatcher::offer` no longer joins a scoped thread running a fresh
current-thread runtime on the async worker, and the host-registry snapshot write + fsync runs on the
blocking pool.

## Background

The 2026-12-04 Desktop log has `CommonRoomPeerRegistry: synced 1 remote daemon(s)` at a steady 2/s but
in bursts of 100–364 in one second: the tick uses `MissedTickBehavior::Burst` while the same branch
awaits `set_metadata` (≤ 5 s), and bursts that large mean 50–180 s stalls of the task's worker. The
analysis's "listeners never removed" suspicion is refuted: one loop, aborted on reconfigure.

## Proposed Changes

### What's Changing

- `tddy-daemon-livekit`: `MissedTickBehavior::Skip` on the sync tick; snapshot recording via the
  blocking pool.
- `tddy-session-activity`: `CodebaseConnectionWatcher::offer` is non-blocking for its async caller.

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
- [ ] Offering peers to the codebase watcher on a current-thread runtime lets another task on that runtime progress meanwhile.
- [ ] Recording a registry snapshot does not run file I/O on the async worker.

## References

- `docs/dev/1-WIP/2026-12-04-bounds-discovery-tick.md` (changeset)
