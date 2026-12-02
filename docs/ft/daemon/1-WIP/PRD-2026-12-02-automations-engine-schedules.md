# Automations engine: scheduled turns and messages - PRD

**Date**: 2026-12-02
**PRD Type**: Enhancement
**Status**: 🚧 In Progress
**Streak**: `#automations` n2 of 4

## Affected Features

- New: `docs/ft/daemon/automations.md` (created at wrap from this PRD)
- [Project concept](../project-concept.md) — § Project-home tools (four new tools)

## Summary

An orchestrator (main or any `orchestrator`-role session) can create **automations**: a **trigger**
plus an **action**, kept per project on this host and run by the daemon. This node ships the engine,
its store, the **time triggers** (`cron`, `interval`) and the **delivery actions** (`send_turn`,
`post_message`), plus the tools `CreateAutomation`, `ListAutomations`, `UpdateAutomation`,
`DeleteAutomation`. Event triggers and the stop/resume actions are n3.

## Background

Operators want standing behaviour without a person or an agent polling: "every weekday at 9:00 tell
main to review open PRs", "every 30 minutes post the stack status into the orchestrator's inbox". n1
turned the idle logic into session events; this node is the engine that consumes them.

## Proposed Changes

### What's Changing

**Model.** An automation is
`{automation_id, name, enabled, trigger, action, created_by_session_id, created_at, updated_at}` plus its
run state `{next_run_at, last_run {at, outcome}, pending}`. Ids are UUID v7.

**Triggers (this node).**
- `{"kind":"cron","expression":"0 9 * * 1-5"}` — standard 5-field cron, evaluated in the **daemon host's
  local time zone** (DST handled by the parser). An expression that does not parse is refused naming it.
- `{"kind":"interval","every_secs":N}` — N ≥ 60 and ≤ 604800 (7 days); first run `N` after creation (or
  after the update that set it), then every `N`.

**Actions (this node).**
- `{"kind":"send_turn","session_id":S,"text":T}` — gives S's agent a turn, delivered as
  `SendSessionMessage` does.
- `{"kind":"post_message","session_id":S,"text":T}` — posts T to S's inbox as `PostSessionMessage` does,
  the sender being the automation's creator session.
- `text` is non-empty, at most 8 KiB.

**Targets.** S must be a session of the automation's project and OS user **on this host**; any other is
refused naming the session (a session on another host names that host). A session may target itself
(main scheduling its own turn is the main use case).

**Running.**
- When a run is **due** the engine looks at the target:
  - **idle** (n1's definition) and not waiting on a question → the action runs now; `last_run.outcome`
    = `delivered` or `failed {error}` (the port's refusal, verbatim);
  - **active**, or waiting on a question / permission → the run becomes **pending** and runs at the
    target's next `became_idle` (n1); a due run arriving while one is pending is **coalesced** (one
    pending run per automation; `last_run` records `coalesced`);
  - **stopped** → nothing runs; `last_run.outcome` = `skipped {reason: "target_stopped"}`.
- **Missed runs are skipped.** The engine keeps no catch-up: after a daemon restart (or a sleep) the next
  run is the next due time after *now*. A pending run survives a restart.
- A disabled automation is never due and drops its pending run.

**Persistence.** `<data dir>/projects/<project_id>/automations.json`, whole-file atomic rewrite on every
change (as `session-watches.json`). Survives restart and the creator's `/clear`.

**Ownership.** Automations are **project-scoped**: any orchestrator-role session of the project and OS
user on this host can list, update and delete every automation; each records its creator. An automation
outlives its creator. At most **32** automations per project per host.

**Tools** (orchestrator-role callers only; others are refused by the role guard):

| Tool | Arguments | Answer |
|---|---|---|
| `CreateAutomation` | `name`, `trigger`, `action`, `enabled?` (default `true`) | the automation |
| `ListAutomations` | — | `{automations}` with run state |
| `UpdateAutomation` | `automation_id`, any of `name`, `trigger`, `action`, `enabled` | the automation; a changed trigger recomputes `next_run_at`, a changed target drops a pending run |
| `DeleteAutomation` | `automation_id` | `{automation_id, deleted: true}` |

`ListAutomations` is read-only (allowed to read-only callers' tool lists).

### What's Staying the Same

- `SendSessionMessage`, `PostSessionMessage` and their refusals — the engine calls the same ports.
- Watches, waits and the idle wake.
- Work-queue schedules (`work_item_schedule`) are a different feature.

## Impact Analysis

### Technical Impact

- New crate `tddy-automations` (model, store, scheduler, runner, ports).
- New dependency **`croner`** (operator-approved 2026-12-02).
- `tddy-tool-engine`: tool defs + JSON port; `read_only.rs`.
- `tddy-daemon-rpc`: dispatch + port impl over the turn and message ports; `tddy-tools` admission.
- `tddy-daemon` / `tddy-session-lifecycle`: start the runner, feed it session events.

### User Impact

Orchestrators gain schedules; nothing runs unless an automation is created.

## Implementation Plan

`#automations` 2/4, on top of n1.

## Acceptance Criteria

- [ ] `CreateAutomation` with a cron trigger answers the automation with `next_run_at` at the next local
      match; an unparsable expression, `every_secs < 60`, empty text, an unknown action kind, a target in
      another project and a 33rd automation are each refused naming the problem.
- [ ] A due `send_turn` to an idle target delivers one turn and records `delivered`.
- [ ] A due `send_turn` to an active target is pending, and is delivered on the target's next
      `became_idle`, once; a second due run meanwhile is coalesced.
- [ ] A due run for a stopped target records `skipped {target_stopped}` and delivers nothing.
- [ ] A due `post_message` lands in the target's inbox from the creator session.
- [ ] After a restart the store is reloaded; a run that came due while down is not run; the next one is.
- [ ] Any orchestrator of the project can list/update/delete an automation another created; a
      non-orchestrator caller is refused.
- [ ] Disabling an automation stops its runs and drops its pending run.

## References

- `#automations` n1 (became_idle), n3 (event triggers, stop/resume), n4 (web list)
- [Watching sessions](../project-concept.md#watching-sessions) — store precedent
