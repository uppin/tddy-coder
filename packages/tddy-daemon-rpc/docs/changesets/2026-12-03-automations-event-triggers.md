# 2026-12-03 — The daemon feeds every log record to the engine and delivers stop and resume

**Type:** Feature · **PR:** #1098 (`#automations` 3/4)

`AutomationTrigger` feeds the engine every record the project log appends — as the watch kind a
session watch would name for the same record, minus the four kinds no event trigger may ask for —
instead of `became_idle` alone, and a full cue channel now makes the trigger wait for the runner
rather than drop the cue: an arm or a cancel is not recoverable from the next tick's state.
`AutomationDelivery` implements the two new ports: `stop_session` stops the target the way
`TerminateSession` does (SIGTERM, plus the tmux session of a tmux run) under a session token minted
for the automation scope's OS user at each use, and `resume_session` resumes through the
`ResumeSession` RPC and, when the action carries a message, waits for the agent to draw and pastes
it into the terminal — refused before anything is resumed when the target's agent takes no message.
`CreateAutomation` and `UpdateAutomation` hold an event trigger's watched sessions to the same
project-on-this-host rule as the action's target.

Cross-package account: [docs/dev/changesets/2026-12-03-automations-event-triggers.md](../../../../docs/dev/changesets/2026-12-03-automations-event-triggers.md).
