# 2026-12-03 — Orchestrators schedule turns and messages with cron and interval automations

**Type:** Feature · **PR:** #1097 (`#automations` 2/4)

New crate: `model` (an automation: trigger, action, run state; serde `tag = "kind"` so a later node
adds variants additively), `limits` (32 per project, 60–604 800 s intervals, 8 KiB text), `error`,
`schedule` (`validate_trigger`, `next_run_after` — 5-field cron in the host's local time zone via
`croner`, intervals anchored at `trigger_set_at_unix_ms`), `store` (`AutomationStore`: per-project
`automations.json`, atomic whole-file rewrite, reload with missed runs skipped and pending runs
kept, and the automations clock the tools anchor a trigger at and the engine advances as it acts)
and `engine` (`AutomationEngine::tick` and `on_session_event` over the `AutomationPorts` trait: due
→ idle runs now / busy goes pending until `became_idle` / stopped skips; coalescing; disabled drops
its pending run).

Cross-package account: [docs/dev/changesets/2026-12-03-automations-engine-schedules.md](../../../../docs/dev/changesets/2026-12-03-automations-engine-schedules.md).
