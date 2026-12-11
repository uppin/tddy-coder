# 2026-12-11 — SignalSessionResponse carries the stop's answer

**Type:** Fix
**PR:** [#1189](https://github.com/uppin/tddy-coder/pull/1189) (`#hard-stop` 1/5)

`session.proto`: `SignalSessionResponse.task_id`, `.outcome`, and `enum StopOutcome`
(`STOP_OUTCOME_UNSPECIFIED`, `EXITED_ON_SIGTERM`, `KILLED_AFTER_GRACE`, `KILLED_ON_CANCEL`,
`ALREADY_GONE`) — the generated `session_pb` follows.
