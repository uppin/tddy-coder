# 2026-12-03 — The engine arms event-triggered runs, and stops or resumes targets

**Type:** Feature · **PR:** #1098 (`#automations` 3/4)

`engine`: `on_session_event` answers a session event for every enabled event-triggered automation of
the event's scope — a matching kind arms (or re-arms) the session's run `delay_secs` ahead, a
`cancel_on` kind disarms it, and a zero delay runs at once. `tick` fires armed runs that are due and
keeps n2's time-trigger and pending semantics for everything else. `attempt` branches by action: a
stopped target's `stop_session` is `skipped {target_stopped}`, a running target's
`resume_session` `skipped {already_running}`, and neither is deferred to `became_idle`. The store
persists `Automation::armed` and skips an armed run that came due while it was closed.

`schedule`: `validate_trigger` validates event triggers (kinds, sessions, delay bound, `cancel_on`
kinds) against `limits`' `EVENT_KINDS` / `EXCLUDED_EVENT_KINDS` / `MAX_EVENT_DELAY_SECS`, and
`next_run` answers `None` for an event trigger, which has no schedule.

Cross-package account: [docs/dev/changesets/2026-12-03-automations-event-triggers.md](../../../../docs/dev/changesets/2026-12-03-automations-event-triggers.md).
