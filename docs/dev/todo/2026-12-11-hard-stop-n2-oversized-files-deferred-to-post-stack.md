# 2026-12-11 — Oversized files grown by #1192, split deferred to post-stack

**Category:** Future enhancement
**Source:** `/pr-wrap` 3.5 file-length gate on PR
[#1192](https://github.com/uppin/tddy-coder/pull/1192) (`#hard-stop` 2/5).
**Status:** Open — deferred, not forgotten. Two of these files are also touched by
other `#hard-stop` nodes, so splitting now would cascade conflicts through their
diffs; the other two are #1192-only files held for the same coordinated follow-up.
The stack's top node owns the sweep decision for the backlog delta.

Files at or over the 500-production-line budget that #1192 grew
(measured `awk '/^[[:space:]]*#\[cfg\(.*test[),]/ {exit} {n++} END {print n+0}'`
over `origin/feature/hard-stop/terminate-task..HEAD`):

| File | Was → Now | + | Why deferred |
|---|---|---|---|
| `packages/tddy-agent-launch/src/terminate_task.rs` | 387 → 592 | +205 | crosses the budget in this PR (the capture step); n1 owns the task and n3's own `3895920af` touches it — split cascades through their diffs |
| `packages/tddy-agent-launch/src/svc_signal_delete_session.rs` | 680 → 740 | +60 | n3 touches it; record updated (`oversized-file-svc-signal-delete-session.md`) |
| `packages/tddy-session-activity/src/session_notifications.rs` | 499 → 504 | +5 | crosses the budget in this PR (five approved `captured: None` literals); held for the coordinated follow-up — new record `oversized-file-session-notifications.md` |
| `packages/tddy-host-roster/src/activity.rs` | 609 → 610 | +1 | record updated (`oversized-file-activity.md`); held for the coordinated follow-up |
| `packages/tddy-rust-typescript-tests/gen/activity_pb.ts` | 2220 → 2228 | +8 | generated output — never split by hand |
| `packages/tddy-rust-typescript-tests/gen/session_pb.ts` | 3685 → 3693 | +8 | generated output — never split by hand |

Records: new `oversized-file-terminate-task.md` (`tddy-agent-launch`) and
`oversized-file-session-notifications.md` (`tddy-session-activity`); new measurement
rows on the existing `oversized-file-svc-signal-delete-session.md` and
`oversized-file-activity.md` records.

**What remains.** A follow-up branch after the `#hard-stop` stack lands, splitting
each non-generated file per its record's **What would close it**, bottom-up.
