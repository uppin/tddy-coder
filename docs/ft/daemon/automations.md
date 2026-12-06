# Automations — scheduled and event-triggered turns and messages

**Status:** Shipped
**Updated:** 2026-12-03

## Overview

An orchestrator (the project's main, or any `orchestrator`-role session of the project) can create
**automations**: a **trigger** plus an **action**, kept per project on this host and run by the
daemon. "Every weekday at 9:00 tell main to review open PRs", "every 30 minutes post the stack
status into the orchestrator's inbox" — standing behaviour without a person or an agent polling.

An automation is `{automation_id, name, enabled, trigger, action, created_by_session_id,
created_at_unix_ms, updated_at_unix_ms, trigger_set_at_unix_ms}` plus its run state
`{next_run_at_unix_ms, last_run: {at_unix_ms, outcome}, pending, armed}` — `armed` holding an event
trigger's delayed runs. Ids are UUID v7. The model, the schedule, the store and the engine are the
`tddy-automations` crate.

## Triggers

| Trigger | Meaning |
|---|---|
| `{"kind":"cron","expression":"0 9 * * 1-5"}` | a standard 5-field cron expression, evaluated in the **daemon host's local time zone** (DST handled by the parser). An expression that does not parse as 5 fields is refused naming it |
| `{"kind":"interval","every_secs":N}` | every `N` seconds, counted from when the trigger was set: the first run `N` after creation (or after the update that set it), then every `N`. `N` is at least 60 and at most 604 800 (7 days) |
| `{"kind":"event","kinds":[…],"session_ids":[…],"delay_secs":N?,"cancel_on":[…]?}` | a **session event**: one of the session's named below reports a record of one of `kinds`. See [Event triggers](#event-triggers) |

### Event triggers

A session event is what a [session watch](session-notifications.md) names a record of a session of
the project on this host. `kinds` takes every kind a watch offers except the four high-volume or
owner-only ones (`activity`, `trunk_commit`, `work_queue`, `github_pr`): `question`, `permission`,
`turn_finished`, `waiting_for_input`, `agent_notification`, `ended`, `message`,
`codebase_connection`, `host`, `became_idle` and `became_active`. An unknown or excluded kind, no `kinds`,
no `session_ids`, an empty session id, or a `delay_secs` above 86 400 (a day) is refused naming the
problem.

When a session in `session_ids` reports an event of one of `kinds`, the automation **arms** a run
for that session `delay_secs` ahead (default 0 — it runs at once, on the event). A further matching
event of the same session re-arms it: the delay restarts. An event of one of `cancel_on`'s kinds for
the same session cancels its armed run; `cancel_on` defaults to `["became_active"]` when `kinds` is
exactly `["became_idle"]` — the shape of "stop it ten minutes after it goes idle" — and to nothing
otherwise. Armed runs are kept in `automations.json` and survive a restart; one whose time passed
while the daemon was down is skipped, as a missed time run is.

## Actions

| Action | Meaning |
|---|---|
| `{"kind":"send_turn","session_id":S,"text":T}` | gives S's agent one new turn, delivered as `SendSessionMessage` delivers it — by the `turn_input` its agent spec declares |
| `{"kind":"post_message","session_id":S,"text":T}` | posts T to S's inbox as `PostSessionMessage` does, the sender being the automation's creator session |
| `{"kind":"stop_session","session_id":S}` | stops S as `TerminateSession` does — SIGTERM, and the tmux session of a tmux run — acting as S's OS user's GitHub identity |
| `{"kind":"resume_session","session_id":S,"text":T?}` | resumes S as `ResumeSession` does, and delivers T into its terminal once its agent has drawn, if given |

`text` is non-empty and at most 8 KiB. The target S must be a session of the automation's project
and OS user **on this host**; any other is refused naming the session. An event trigger's watched
sessions are held to the same rule. A session may target itself — main scheduling its own turn is
the main use case.

## Running

When a run is **due** (`next_run_at_unix_ms` has passed, or an armed run's time has come), the engine
asks what the target is doing:

- **idle** — its agent is live, not mid-turn, and waits on no question or permission — the action
  runs now; `last_run.outcome` is `delivered`, or `failed {error}` with the delivery port's refusal
  verbatim.
- **busy** — mid-turn, or waiting on a question or a permission — the run becomes **pending** and
  runs at the target's next `became_idle`; a due run arriving while one is pending is
  **coalesced** into it (one pending run per automation; `last_run` records `coalesced`).
- **stopped** — no agent is held for it — nothing runs; `last_run.outcome` is
  `skipped {reason: "target_stopped"}`.

`stop_session` and `resume_session` are not deferred this way — they run whatever the target is
doing, which is their point: a stopped target's `stop_session` records
`skipped {reason: "target_stopped"}`, and a running target's `resume_session` records
`skipped {reason: "already_running"}`. A stop deferred until idle is expressed with an event
trigger, not by parking the action.

**Missed runs are skipped, never caught up.** After a daemon restart (or a sleep) the next run is
the next due time after *now*. A pending run survives a restart. A disabled automation is never due
and drops its pending run. The engine reads no clock of its own: its runner ticks it every second
with the wall clock, and its tests name their own `now`.

The engine's clock is one: the **store's automations clock**, set when the store is opened and
advanced by the engine to every `now` it acts at. The automation tools anchor a new or changed
trigger at it, so a trigger is anchored at the same `now` the engine runs on — never a second clock.

## Persistence

`<data dir>/projects/<project_id>/automations.json`, one whole-file atomic rewrite on every change
(as `session-watches.json`), reloaded when the store is opened. Automations and their armed runs
survive a daemon restart and the creator's `/clear`.

## Ownership

Automations are **project-scoped** and **OS-user-scoped**: any orchestrator-role session of the
project, of the same OS user, on this host can list, update and delete every automation; each
records its creator, and an automation outlives its creator. At most **32** automations per project
per host.

## The tools

| Tool | Arguments | Answers |
|---|---|---|
| `CreateAutomation` | `name`, `trigger` (a [trigger](#triggers)), `action` (an [action](#actions)), `enabled?` (default `true`) | the automation, with its first run computed |
| `ListAutomations` | — | `{automations}` with each one's run state, `armed` included |
| `UpdateAutomation` | `automation_id`, any of `name`, `trigger`, `action`, `enabled` | the automation; a changed trigger is re-anchored at now and its next run recomputed; a changed target, or disabling, drops a pending run |
| `DeleteAutomation` | `automation_id` | `{automation_id, deleted: true}` |

The four tools are an orchestrator's: a session that is not one is refused as the tool's own answer,
naming the rule. The engine runs what is due whether or not any session is connected; nothing runs
unless an automation is created. See [Project-home tools](project-concept.md#project-home-tools)
for where the tools sit in the catalog.

## On the web

The dashboard lists a project's automations **read-only**: an **Automations** section of the Work
queue pane, under the pending-waits indicator (`SessionWorkQueueTab` mounts `AutomationsSection` of
`tddy-workqueue-web`, fed by the `useAutomations` hook of `tddy-session-web`). The hook polls
`ProjectService.ListProjectAutomations` every few seconds — the pending waits' cadence — and names
the session's project. One row per automation: its name, trigger and action as the daemon words
them (`every 30 min`, `cron 0 9 * * 1-5`, `on became_idle of <session> + 10 min` —
`Trigger::summary` / `Action::summary`), whether it is enabled (a disabled one dimmed), when it
runs next and what its last run did, relative ("in 4 min", "12 min ago") with the absolute time as
a tooltip. A pending run reads "pending — waiting for <session> to become idle". A project without
automations shows "No automations"; a failed listing shows its error. Editing stays with the
[tools](#the-tools).

## Boundaries

- **Targets are this host's.** An automation never reaches a session on another host — the target,
  and an event trigger's watched sessions, are checked against the caller's project on this host at
  creation, and delivery is this host's. See
  [`docs/dev/todo/2026-12-03-automations-targets-are-this-host-only.md`](../../dev/todo/2026-12-03-automations-targets-are-this-host-only.md).
- **A stop reaches only what this daemon holds.** A session alive but not held by this daemon is not
  active: `stop_session` records `skipped {reason: "target_stopped"}` for it, as `TerminateSession`
  answers.
- **No event-session target.** An action names its target session explicitly; "the session of the
  event" as a placeholder target is not offered. See
  [`docs/dev/todo/2026-12-03-automations-event-session-target.md`](../../dev/todo/2026-12-03-automations-event-session-target.md).
- **No web editing** — the dashboard lists automations read-only (see [On the web](#on-the-web));
  create, edit and delete stay with the tools.
- `SendSessionMessage`, `PostSessionMessage` and their refusals are unchanged — the engine calls the
  same ports — as are watches, waits and the idle wake, and the work-queue schedules
  (`work_item_schedule`), which are a different feature.
