# 2026-12-04 — Bounded activity frames reach session-room mirrors; the room reads appended bytes only

**Type:** Bug Fix

PR [#1134](https://github.com/uppin/tddy-coder/pull/1134) (`#bounds` 2/13, `feature/bounds/activity-frame`).

## What shipped

- `tddy-daemon-livekit`: `activity_frame` in `session_activity_feed.rs` builds each `session.activity` broadcast as the `AgentActivityRecord` proto with `input` and `result` unset. `changed_paths` trims from the end to fit `MAX_BROADCAST_PAYLOAD_BYTES` (8 KiB). `ActivityTail` in the same module reads `agent-activity.jsonl` from its offset, leaves a partial row for the next read, restarts at 0 on truncation, coalesces by `call_id` with `superseded`, and caps the retained set at `AGENT_ACTIVITY_READ_CAP`. The session-room poll uses both. Detail: [session-room.md](../../../packages/tddy-daemon-livekit/docs/session-room.md), [session-room.md (product)](../../ft/daemon/session-room.md).
- `tddy-fs`: `Fs::read_from` returns bytes from an offset (default: slice of a whole read; `DiskFs` seeks; `MemFs` slices). `MemFs` counts only sliced bytes in `bytes_read`. `mem.rs` decomposes with the node tree in `mem/tree.rs`. Detail: [filesystem-port.md](../../../packages/tddy-fs/docs/filesystem-port.md).
- `tddy-changeset`: the `superseded` coalescing rule is public, shared by the tail reader and the whole-file reader.

No proto, `agent-activity.jsonl` format, `StreamSessionActivity`, or 8 KiB limit change.

## Verification

- Acceptance: 7/7 in `session_activity_frame_acceptance.rs`.
- Scoped tests: 45 suites green (`tddy-daemon-livekit`, `tddy-fs`, `tddy-changeset`).
- Clippy and `cargo fmt --check`: clean.

## Code issues

- `packages/tddy-fs/docs/code-issues/oversized-file-mem.md`: closed. `mem.rs` 789 → 464 production lines via restructure into `mem/tree.rs` (348).
- `packages/tddy-daemon-livekit/docs/code-issues/oversized-file-session-room.md`: narrowed 2,682 → 2,676 production lines; stays open.

## Backlog

- `2026-10-24-session-room-activity-broadcast-over-8k-dropped`: resolved.
