# 2026-12-11 — The capture step in the termination task

**Type:** Feature
**PR:** [#1192](https://github.com/uppin/tddy-coder/pull/1192) (`#hard-stop` 2/5)

`terminate_capture.rs` (`CaptureStep`, the `AgentCapturer` port with `OsCapturer`,
`CaptureAnnouncer`, `notification_for_capture`, `freeze_captures_dir`): `TerminateAgent`
gains `capture: Option<CaptureStep>` (`None` for a caller-requested SIGKILL). On grace
expiry the task captures, then kills; a cancel during the capture abandons it and kills
at once (`KILLED_ON_CANCEL`); the log names the directory and each tool's outcome.
`TerminationOutcome::KilledAfterGrace` gains `capture: Option<PathBuf>`. File-length
note: `terminate_task.rs` 387 → 592, recorded in
`docs/code-issues/oversized-file-terminate-task.md`; `svc_signal_delete_session.rs`
680 → 740, new row on its record; both splits deferred to a post-stack follow-up.
