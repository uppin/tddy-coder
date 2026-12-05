# 2026-12-04 — Bounded activity frames and an incremental activity-log tail

**Type:** Bug Fix

`session_activity_feed.rs` holds `activity_frame` and `ActivityTail`. `activity_frame` builds each `session.activity` broadcast as the `AgentActivityRecord` proto with `input` and `result` unset, `changed_paths` trimmed from the end to fit `MAX_BROADCAST_PAYLOAD_BYTES`. `ActivityTail` reads `agent-activity.jsonl` from its offset, leaves a partial row for the next read, restarts at 0 on truncation, coalesces by `call_id` with `superseded`, and caps the retained set at `AGENT_ACTIVITY_READ_CAP`. The session-room poll uses both. Detail: [session-room.md](../session-room.md).

Acceptance: 7/7 in `tests/session_activity_frame_acceptance.rs`. Scoped tests: 45 suites green across `tddy-daemon-livekit`, `tddy-fs` and `tddy-changeset`; clippy and `cargo fmt --check` clean.

`session_room.rs` measures 2,682 → 2,676 production lines; its oversized-file record stays open.

Cross-package entry: [2026-12-04-bounds-activity-frame.md](../../../../docs/dev/changesets/2026-12-04-bounds-activity-frame.md).
