# 2026-12-03 — The automation tools offer event triggers and the stop and resume actions

**Type:** Feature · **PR:** #1098 (`#automations` 3/4)

The `CreateAutomation` / `UpdateAutomation` schemas widen: `trigger` takes
`{"kind":"event","kinds","session_ids","delay_secs"?,"cancel_on"?}` — its kinds are the watch kinds
less the four excluded ones, a list a test holds against `tddy_session_activity`'s `WatchKind` — and
`action` takes `stop_session` and `resume_session`. Validation stays the port's own: the tools hand
what the call named to the port, which refuses naming the problem.

Cross-package account: [docs/dev/changesets/2026-12-03-automations-event-triggers.md](../../../../docs/dev/changesets/2026-12-03-automations-event-triggers.md).
