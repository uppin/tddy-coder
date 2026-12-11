# 2026-12-11 — Stops answer task_id and outcome

**Type:** Fix
**PR:** [#1189](https://github.com/uppin/tddy-coder/pull/1189) (`#hard-stop` 1/5)

`SignalSessionResponse` gains `task_id` and `outcome`; the `TerminateSession` tool answers both, and
project delete stops each session through a termination task. Covered by `terminate_session_acceptance` 9/9.
