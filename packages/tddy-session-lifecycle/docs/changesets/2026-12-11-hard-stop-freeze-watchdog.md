# 2026-12-11 — The freeze watchdog gathers, captures once, and ticks

**Type:** Feature
**PR:** [#1197](https://github.com/uppin/tddy-coder/pull/1197) (`#hard-stop` 4/5)

`connection_service::svc_freeze_watchdog` (new): `freeze_observations` builds one
observation per live local session — phase and `updated_at` from `.session.yaml`,
the main handle's capture `end_offset`, the process tree's CPU seconds over the
roots `session_process_roots` already computes (remote-target sessions skipped,
they have no local tree). `tick_freeze_watchdog(&mut FreezeWatchdog, Instant)`
observes every session, forgets watches with no observation left, and spawns one
kept `capture_agent` task (`CAPTURE_TASK_KIND`) per verdict: `capture_process`
with `CaptureTrigger::QuietTooLong` under the stop-capture budget, logging the
directory and each tool, publishing #1192's `AgentCaptured` notice with trigger
`quiet-too-long`. It sends no signal, ever. `spawn_freeze_watchdog(host,
&config)` returns `None` when `!enabled`, else a 60 s interval loop owning the
watchdog. Four integration tests: capture + notification once per episode, a
waiting session never flagged, no signal to the agent, re-arm on activity (pinned
at unit level). `test_util/held_agents.rs`: new `SitsSilent` temperament — a stub
that reports ready, then blocks reading its terminal, so it writes nothing, uses
no CPU, and keeps every signal's default action.
