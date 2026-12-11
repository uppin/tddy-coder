# 2026-12-11 — Capture budget and the captured-agent notice

**Type:** Feature
**PR:** [#1192](https://github.com/uppin/tddy-coder/pull/1192) (`#hard-stop` 2/5)

`config/session_stop.rs`: `capture_budget_secs` (`u64`, default 10) with
`capture_budget()`; `stop_answer_deadline()` is now grace + capture budget + slack.
`SessionNotificationSource::AgentCaptured` with `CaptureNotice { trigger, path, pid }`
in the new `SessionNotification.captured` field (AttentionRequired); the project log
stores it as `agent_captured` and the web relay sends
`SESSION_NOTIFICATION_SOURCE_AGENT_CAPTURED = 7`.
