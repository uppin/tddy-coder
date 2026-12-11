# 2026-12-11 — The TerminateSession tool answers task_id and outcome

**Type:** Fix
**PR:** [#1189](https://github.com/uppin/tddy-coder/pull/1189) (`#hard-stop` 1/5)

`project_home_terminate.rs` runs the stop as a `terminate_session` task and answers its `task_id` and
`outcome` (`as_str_name`) in the tool JSON — pinned by `terminate_session_acceptance`, not by a separate test.
