# 2026-12-03 — Orchestrators schedule turns and messages with cron and interval automations

An orchestrator of a project can create **automations** — a trigger plus an action — through four
new project-home tools (`CreateAutomation`, `ListAutomations`, `UpdateAutomation`,
`DeleteAutomation`), and the daemon's engine runs them. Triggers are time-based: a 5-field `cron`
expression in the daemon host's local time zone, or an `interval` of 60 s to 7 days anchored at the
moment the trigger was set. Actions are delivery: `send_turn` (a turn into the target's terminal, as
`SendSessionMessage` delivers it) and `post_message` (a post into the target's inbox from the
automation's creator session).

A run that comes due while its target is busy is held until the target's next `became_idle`, later
due runs coalescing into the hold; a run for a stopped target is recorded as skipped; a run missed
while the daemon was down is skipped, never caught up. Automations live in
`<data dir>/projects/<project_id>/automations.json`, survive restarts, are project-scoped (any
orchestrator of the project manages them all) and capped at 32 per project per host. A new crate,
`tddy-automations`, holds the model, schedule, store, engine and ports; the engine is fed the host's
`became_idle` records and ticked every second by the daemon's runner.

See [Automations](../automations.md) and
[Project concept § Project-home tools](../project-concept.md#project-home-tools).

Targets are this host's only; event triggers, the stop/resume actions and the web surface are not in
this change.
