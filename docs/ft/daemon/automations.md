# Automations — scheduled turns and messages

**Status:** Shipped
**Updated:** 2026-12-03

## Overview

An orchestrator (the project's main, or any `orchestrator`-role session of the project) can create
**automations**: a **trigger** plus an **action**, kept per project on this host and run by the
daemon. "Every weekday at 9:00 tell main to review open PRs", "every 30 minutes post the stack
status into the orchestrator's inbox" — standing behaviour without a person or an agent polling.

An automation is `{automation_id, name, enabled, trigger, action, created_by_session_id,
created_at_unix_ms, updated_at_unix_ms, trigger_set_at_unix_ms}` plus its run state
`{next_run_at_unix_ms, last_run: {at_unix_ms, outcome}, pending}`. Ids are UUID v7. The model, the
schedule, the store and the engine are the `tddy-automations` crate.

## Triggers

| Trigger | Meaning |
|---|---|
| `{"kind":"cron","expression":"0 9 * * 1-5"}` | a standard 5-field cron expression, evaluated in the **daemon host's local time zone** (DST handled by the parser). An expression that does not parse as 5 fields is refused naming it |
| `{"kind":"interval","every_secs":N}` | every `N` seconds, counted from when the trigger was set: the first run `N` after creation (or after the update that set it), then every `N`. `N` is at least 60 and at most 604 800 (7 days) |

## Actions

| Action | Meaning |
|---|---|
| `{"kind":"send_turn","session_id":S,"text":T}` | gives S's agent one new turn, delivered as `SendSessionMessage` delivers it — by the `turn_input` its agent spec declares |
| `{"kind":"post_message","session_id":S,"text":T}` | posts T to S's inbox as `PostSessionMessage` does, the sender being the automation's creator session |

`text` is non-empty and at most 8 KiB. The target S must be a session of the automation's project
and OS user **on this host**; any other is refused naming the session. A session may target itself —
main scheduling its own turn is the main use case.

## Running

When a run is **due** (`next_run_at_unix_ms` has passed), the engine asks what the target is doing:

- **idle** — its agent is live, not mid-turn, and waits on no question or permission — the action
  runs now; `last_run.outcome` is `delivered`, or `failed {error}` with the delivery port's refusal
  verbatim.
- **busy** — mid-turn, or waiting on a question or a permission — the run becomes **pending** and
  runs at the target's next `became_idle`; a due run arriving while one is pending is
  **coalesced** into it (one pending run per automation; `last_run` records `coalesced`).
- **stopped** — no agent is held for it — nothing runs; `last_run.outcome` is
  `skipped {reason: "target_stopped"}`.

**Missed runs are skipped, never caught up.** After a daemon restart (or a sleep) the next run is
the next due time after *now*. A pending run survives a restart. A disabled automation is never due
and drops its pending run. The engine reads no clock of its own: its runner ticks it every second
with the wall clock, and its tests name their own `now`.

The engine's clock is one: the **store's automations clock**, set when the store is opened and
advanced by the engine to every `now` it acts at. The automation tools anchor a new or changed
trigger at it, so a trigger is anchored at the same `now` the engine runs on — never a second clock.

## Persistence

`<data dir>/projects/<project_id>/automations.json`, one whole-file atomic rewrite on every change
(as `session-watches.json`), reloaded when the store is opened. Automations survive a daemon restart
and the creator's `/clear`.

## Ownership

Automations are **project-scoped** and **OS-user-scoped**: any orchestrator-role session of the
project, of the same OS user, on this host can list, update and delete every automation; each
records its creator, and an automation outlives its creator. At most **32** automations per project
per host.

## The tools

| Tool | Arguments | Answers |
|---|---|---|
| `CreateAutomation` | `name`, `trigger`, `action`, `enabled?` (default `true`) | the automation, with its first run computed |
| `ListAutomations` | — | `{automations}` with each one's run state |
| `UpdateAutomation` | `automation_id`, any of `name`, `trigger`, `action`, `enabled` | the automation; a changed trigger is re-anchored at now and its next run recomputed; a changed target, or disabling, drops a pending run |
| `DeleteAutomation` | `automation_id` | `{automation_id, deleted: true}` |

The four tools are an orchestrator's: a session that is not one is refused as the tool's own answer,
naming the rule. The engine runs what is due whether or not any session is connected; nothing runs
unless an automation is created. See [Project-home tools](project-concept.md#project-home-tools)
for where the tools sit in the catalog.

## Boundaries

- **Targets are this host's.** An automation never reaches a session on another host — the target is
  checked against the caller's project on this host at creation, and delivery is this host's. See
  [`docs/dev/todo/2026-12-03-automations-targets-are-this-host-only.md`](../../dev/todo/2026-12-03-automations-targets-are-this-host-only.md).
- **No event triggers yet** (`became_idle` as a trigger, `delay_secs`, `cancel_on`) and no
  `stop_session` / `resume_session` actions — the trigger and action enums are shaped so adding a
  variant is additive.
- **No web surface** — the dashboard neither lists nor edits automations yet.
- `SendSessionMessage`, `PostSessionMessage` and their refusals are unchanged — the engine calls the
  same ports — as are watches, waits and the idle wake, and the work-queue schedules
  (`work_item_schedule`), which are a different feature.
