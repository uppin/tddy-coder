# 2026-12-03 — Automations are triggered by session events, and can stop or resume a session

**Type:** Feature · **PR:** #1098 (`#automations` 3/4)

`Trigger::Event { kinds, session_ids, delay_secs, cancel_on }`: a matched event of a watched session
runs the action at once when `delay_secs` is 0, otherwise arms a delayed run for that session that a
further matching event re-arms and a `cancel_on` event cancels (`cancel_on` defaults to
`became_active` when `kinds` is exactly `became_idle`). Armed runs live in `Automation::armed`
(`ArmedRun { session_id, due_at_unix_ms }`), are persisted, fire in `tick` when due, and one missed
while the store was closed is skipped. Validation refuses an unknown or excluded kind (the four
high-volume or owner-only watch kinds), empty kinds or sessions, and a delay above a day
(`EVENT_KINDS` / `EXCLUDED_EVENT_KINDS` / `MAX_EVENT_DELAY_SECS` in `limits`); `schedule::next_run`
answers `None` for an event trigger, which has no schedule. `Action::StopSession` and
`Action::ResumeSession { text? }` run whatever the target's activity — a stopped target's stop
records `skipped {target_stopped}`, a running target's resume `skipped {already_running}` — and the
`AutomationPorts` trait grew `stop_session` and `resume_session` (refusing by default), with
`SkipReason::AlreadyRunning` beside n2's.

Per-package accounts: `packages/tddy-daemon-rpc/docs/changesets/`,
`packages/tddy-session-activity/docs/changesets/`, `packages/tddy-tool-engine/docs/changesets/` —
same date and slug.

Feature: [docs/ft/daemon/automations.md](../../ft/daemon/automations.md). Targets are this host's
only (`docs/dev/todo/2026-12-03-automations-targets-are-this-host-only.md`); "the session of the
event" as a placeholder target is deferred
(`docs/dev/todo/2026-12-03-automations-event-session-target.md`); the web surface is n4's.
