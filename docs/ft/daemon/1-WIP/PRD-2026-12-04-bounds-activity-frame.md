# Large tool calls reach session-room mirrors, and the room stops re-reading the activity log - PRD

**Date**: 2026-12-04
**PRD Type**: Bug Fix
**Streak**: `#bounds` 3/14 (`feature/bounds/activity-frame`)

## Affected Features

- [docs/ft/daemon/session-room.md](../session-room.md) — the `session.activity` broadcast
- [docs/ft/daemon/session-worktree-sync.md](../session-worktree-sync.md) — mirrors no longer take a sequence gap for a large call

## Summary

The session room broadcasts each new agent-activity record as a **metadata frame**: call id, tool name,
status, times, head commit, activity sequence, changed paths, and the byte sizes of the omitted input and
result — never the bodies. A frame is guaranteed to fit the 8 KiB broadcast limit (an oversized changed-
path list is trimmed and flagged). The room's poll reads only the bytes appended to
`agent-activity.jsonl` since its last tick instead of the whole file every 2 s.

## Background

624 activity records were refused as too large in the 2026-12-04 Desktop log
(`docs/dev/todo/2026-10-24-session-room-activity-broadcast-over-8k-dropped.md`). The only consumers of
the topic (session sync mirrors, session-agent clones) read `activity_seq`, `call_id` and `status`; a
dropped record makes the next delta's `prev_seq` mismatch, raising `SequenceGap` and a full reconcile
from the WIP ref — a git fetch. The web Activity pane uses the chunked `StreamSessionActivity` stream
and is unaffected. Meanwhile the room re-reads the whole JSONL (full tool I/O) on every poll.

## Proposed Changes

### What's Changing

- `tddy-daemon-livekit`: an activity-frame builder and an incremental JSONL tail reader, used by the
  session room's poll.

### What's Staying the Same

- `agent-activity.jsonl` content; `StreamSessionActivity`; the 8 KiB limit (still refuse, never chunk).

## Impact Analysis

### Technical Impact

`tddy-daemon-livekit` only; new module beside `session_room.rs` (which is over its file budget).

### User Impact

Mirrors stop falling back to full reconciles after a large tool call.

## Implementation Plan

One PR: frame builder, tail reader, adoption in the poll.

## Acceptance Criteria

- [ ] A record whose result is 20 KiB is broadcast as a frame under 8 KiB carrying its call id, status, sequence and the result's byte size.
- [ ] A record whose changed paths alone exceed the limit is broadcast with a trimmed list and `changed_paths_truncated`.
- [ ] A mirror receiving consecutive frames, one of them for a 20 KiB call, sees no sequence gap.
- [ ] A poll after N appended rows reads only those rows' bytes; a truncated or replaced file is re-read from the start.

## References

- `docs/dev/1-WIP/2026-12-04-bounds-activity-frame.md` (changeset)
