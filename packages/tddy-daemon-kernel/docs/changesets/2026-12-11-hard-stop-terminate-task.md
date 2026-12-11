# 2026-12-11 — The session_stop grace setting

**Type:** Fix
**PR:** [#1189](https://github.com/uppin/tddy-coder/pull/1189) (`#hard-stop` 1/5)

`DaemonConfig.session_stop: SessionStopConfig` (`config/session_stop.rs`), `grace_secs` default 30,
and `stop_answer_deadline()` — the grace plus slack — which a forwarded `SignalSession`/`TerminateSession`
waits instead of the default forward timeout.
