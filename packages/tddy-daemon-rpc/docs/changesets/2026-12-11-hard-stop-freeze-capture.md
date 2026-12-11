# 2026-12-11 — The stop answers its capture, the task captures first

**Type:** Feature
**PR:** [#1192](https://github.com/uppin/tddy-coder/pull/1192) (`#hard-stop` 2/5)

`terminate_session_dir` builds the `CaptureStep` from `session_stop.capture_budget()`
and answers `capture_path`; the `TerminateSession` tool answers it too; a
caller-requested SIGKILL passes `capture: None`. Telegram forwards the
`AGENT_CAPTURED` attention notice; no session-watch kind matches it.
