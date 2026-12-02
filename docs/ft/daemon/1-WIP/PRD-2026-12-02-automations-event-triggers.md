# Automations: event triggers, stop and resume - PRD

**Date**: 2026-12-02
**PRD Type**: Enhancement
**Status**: 🚧 In Progress
**Streak**: `#automations` n3 of 4

## Affected Features

- `docs/ft/daemon/automations.md` (n2's feature doc) — event triggers, two more actions
- [Project concept](../project-concept.md) — § Project-home tools (trigger/action schemas widen)

## Summary

Automations can be triggered by **session events** — every kind a watch can ask for, including n1's
`became_idle` / `became_active` — optionally **delayed** and **cancelled** by a later event of the same
session, and can **stop** or **resume** a session. With it the retired "stop main after 10 minutes idle"
is one automation an orchestrator may create.

## Proposed Changes

### What's Changing

**Event trigger.**
```json
{"kind":"event","kinds":["became_idle"],"session_ids":["<main>"],
 "delay_secs":600,"cancel_on":["became_active"]}
```
- `kinds`: one or more watch kinds (`question`, `permission`, `turn_finished`, `waiting_for_input`,
  `agent_notification`, `ended`, `message`, `became_idle`, `became_active`, …); `activity`, `trunk_commit`,
  `work_queue` and `github_pr` are refused (high-volume or owner-only kinds) naming the kind.
- `session_ids`: one or more sessions of the project on this host (required).
- `delay_secs` (default 0, at most 86400): a matched event arms a **delayed run** for that session; a
  further matching event of the same session re-arms it (the delay restarts).
- `cancel_on` (default `["became_active"]` when `kinds` is exactly `["became_idle"]`, else `[]`): an event
  of one of these kinds for the same session cancels its armed delayed run; `last_run` is unchanged.
- Delayed runs are kept in `automations.json` and survive a restart; one whose time passed while the
  daemon was down is **skipped** (as missed time runs are).
- Every record the project log appends is offered to the engine once, in `seq` order.

**Actions.**
- `{"kind":"stop_session","session_id":S}` — the stop `TerminateSession` makes; a session already stopped
  records `skipped {target_stopped}`. A session alive but not held by this daemon is not active and is
  skipped the same way (known limitation, as `TerminateSession`).
- `{"kind":"resume_session","session_id":S,"text":T?}` — as `ResumeSession`; a running session records
  `skipped {already_running}`.
- `stop_session` and `resume_session` run when due whatever the target's activity — they are not deferred
  to `became_idle` (a stop deferred until idle is expressed with an event trigger instead).

### What's Staying the Same

- n2's time triggers, delivery actions, store, ownership and limits.
- n1's transition semantics.

## Acceptance Criteria

- [ ] An automation `event{became_idle, [main], delay 600}` + `stop_session(main)`: main reports `Done`,
      600 s later main is stopped; `Running` before then cancels it and nothing stops.
- [ ] An event trigger with no delay runs its action on the event (`turn_finished` of a child →
      `post_message` to main).
- [ ] A re-matching event restarts the delay.
- [ ] A delayed run survives a restart; one that came due while down is skipped.
- [ ] `resume_session` of a stopped session resumes it (and delivers `text`); of a running one records
      `already_running`.
- [ ] Refused: an unknown or excluded kind, empty `session_ids`, a session elsewhere, `delay_secs` > 86400.

## References

- `#automations` n1, n2, n4
