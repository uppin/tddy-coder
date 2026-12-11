# 2026-12-11 — Close and Delete stop through the termination task

**Type:** Fix
**PR:** [#1189](https://github.com/uppin/tddy-coder/pull/1189) (`#hard-stop` 1/5)

Close's `end_main` and Delete run a `terminate_session` task (`StopCause::Close`, `StopCause::Delete`)
before anything else the session holds is stopped. Covered by `close_session` 66/66 and
`delete_session_escalation` 2/2. File-length note: `test_util.rs` 531 → 544 production lines, recorded in
`docs/code-issues/oversized-file-test-util.md`, split deferred to a post-stack follow-up.
