# 2026-12-11 — The termination task and its stop target

**Type:** Fix
**PR:** [#1189](https://github.com/uppin/tddy-coder/pull/1189) (`#hard-stop` 1/5)

`terminate_task.rs` (`TERMINATE_TASK_KIND = "terminate_session"`, `StopCause`, `TerminationOutcome`)
and `stop_target.rs` (`StopTarget::resolve`, `group_to_kill`): SIGTERM the held target, wait the
grace, SIGKILL the pid and its own group on expiry, kill at once on cancel. `svc_signal_delete_session.rs`
routes every per-session stop through `terminate_session_dir`. File-length note: `svc_signal_delete_session.rs`
541 → 680 production lines, recorded in `docs/code-issues/oversized-file-svc-signal-delete-session.md`,
split deferred to a post-stack follow-up.
