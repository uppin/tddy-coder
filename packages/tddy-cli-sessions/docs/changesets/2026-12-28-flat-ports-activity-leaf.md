# 2026-12-28 — The reaper signals pids through the session-activity `api`

**Type:** Refactor

`#flat-ports` 8/16 ([#1478](https://github.com/uppin/tddy-coder/pull/1478)). `reap_or_kill`'s
liveness probe and `SIGKILL` now come from `tddy_session_activity_api::api::process_probe`
(`is_pid_alive`, `signal_pid`) instead of the session-activity implementation, taking no edge onto
the activity handling. No behaviour change: the same `kill(2)` semantics, `EPERM` still read as
alive.
