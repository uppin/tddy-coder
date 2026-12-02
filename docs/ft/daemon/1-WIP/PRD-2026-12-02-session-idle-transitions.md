# Session idle transitions; main is no longer auto-stopped - PRD

**Date**: 2026-12-02
**PRD Type**: Requirement Update
**Status**: 🚧 In Progress
**Streak**: `#automations` n1 of 4

## Affected Features

- [Project-home auto-stop](../project-home-auto-stop.md) — **retired**: main is never stopped for idleness
- [Project concept](../project-concept.md) — § Orchestrator sessions ("auto-stop alone matches
  `project-home`"), § Watching sessions (two new kinds; the live-watch hold-off goes away with the stop)
- [Session notifications](../session-notifications.md) — two new notification sources
- [Daemon settings](../daemon-settings.md) — `project_home.idle_stop_secs` is retired

## Summary

The daemon stops stopping a project's **main** (role `project-home`) after
`project_home.idle_stop_secs` of idleness. In its place, the idle logic becomes a source of **session
events**: whenever a session's agent changes between *active* and *idle*, the daemon publishes
`became_active` / `became_idle`, records it in the project notification log, and offers it to watches as
two new watch kinds. These events are what the automations engine (`#automations` n2, n3) is driven by;
stopping an idle main becomes an automation an orchestrator can create (n3), never a default.

## Background

`#project-home` 6/7 (PR #701) added a 30-second reaper that stops main once its hook-reported status has
not been `Running` for 10 minutes (default). It resumes the same conversation on the next ensure, but in
practice it interrupts an operator's standing main (monitors and waits die with it, the next open pays a
resume) and its policy is hard-coded: one role, one action, one condition. The operator asked
(2026-12-02) to stop idle-terminating main and to turn the mechanism into a generic, event-driven
automations engine.

## Proposed Changes

### What's Changing

1. **Main is never auto-stopped.** The reaper, its 30 s task and its host entry point are removed.
2. **`project_home.idle_stop_secs` is retired.** A config still carrying it **loads**, the value is
   ignored, and the daemon logs one warning at startup naming the key and saying that stopping an idle
   session is now an automation. No other key of `project_home:` exists, so an empty section is
   accepted silently.
3. **One definition of active / idle.** A session is **active** while its reported status is `Running`
   or `ExecutingTool`; any other status (`Started`, `WaitingForInput`, `Done`), or none, is **idle**.
   `Ended` is neither: the agent is gone (the existing `ended` kind).
4. **Transitions are events.** On every `ReportSessionStatus` the daemon compares the status it held
   with the reported one:
   - idle (or none, or `Ended`) → active: **`became_active`**;
   - active → idle: **`became_idle`**;
   - a session that comes up — `Started` with no previous status, or after `Ended` — is idle and emits
     **`became_idle`** (a live agent that is not mid-turn is idle);
   - a report that does not cross the line (e.g. `Running` → `ExecutingTool`, `Done` → `WaitingForInput`)
     emits nothing; `Ended` emits nothing new (it is `ended`).
5. **Recorded and watchable.** Each transition is published on the notification bus as its own source
   (`BecameIdle`, `BecameActive`), recorded in the project notification log like any other record, and
   matched by two new watch kinds `became_idle` / `became_active` (`CreateSessionWatch` `kinds`, the
   tool schema, `tddy-tools monitor --kinds`). They follow every existing watch rule (visibility,
   ownership, delivery, wake opt-in).
6. **Not for the operator.** The drawer, Telegram, the desktop and `ReadProjectNotifications` skip them,
   as they skip a session's own sources: an idle/active flip is machine signal, not attention.

### What's Staying the Same

- Orchestrator sessions are still never stopped; nothing else is stopped for idleness either.
- `TerminateSession`, explicit stops and `EnsureProjectHomeSession` resume are unchanged.
- The existing kinds `turn_finished` / `waiting_for_input` keep their meaning; a `Done` report can produce
  both a `turn_finished` and a `became_idle` record.
- The idle wake's own predicate (`orchestrator_is_idle`) keeps its extra conditions (live terminal, no
  own question); it agrees with item 3 on statuses.

## Impact Analysis

### Technical Impact

- `tddy-agent-launch`: `project_home_idle.rs` deleted (operator-approved 2026-12-02).
- `tddy-session-lifecycle`: `reap_idle_project_home_sessions` removed; two idle-stop acceptance suites
  deleted (operator-approved).
- `tddy-daemon`: reaper task and its wiring removed; startup warning for the retired key.
- `tddy-daemon-kernel`: two notification sources; config key kept parseable, flagged retired.
- `tddy-session-activity`: transition detection in the status handler; two watch kinds.
- `tddy-tool-engine`: `WATCH_KINDS` gains two names.

### User Impact

- Operators: main stays up until they stop it. A daemon.yaml with `idle_stop_secs` keeps working, with a
  warning.
- Orchestrators: can watch `became_idle` / `became_active` of the sessions they see.

## Implementation Plan

One PR (`#automations` 1/4): delete the reaper path, add the transition detector at the status handler,
the two sources and kinds, the retired-key warning, docs.

## Acceptance Criteria

- [ ] A daemon config with `project_home: { idle_stop_secs: 600 }` loads, and its retired-key warnings
      name `project_home.idle_stop_secs`; a config without it yields no warning.
- [ ] No daemon task, host method or module stops a session for idleness.
- [ ] `Running` reported for an idle session publishes exactly one `became_active`; `Done` reported for a
      `Running` session publishes `became_idle` (beside its usual `Done` notification).
- [ ] `Started` with no previous status publishes `became_idle`; `Running` → `ExecutingTool` and
      `Done` → `WaitingForInput` publish no transition; `Ended` publishes no transition.
- [ ] A watch with `kinds: ["became_idle"]` over a session receives its `became_idle` record and nothing
      for its `became_active`; `WatchKind::parse("became_active")` and the tool schema accept both names.
- [ ] The drawer stream / Telegram / `ReadProjectNotifications` never surface a transition record.
- [ ] `docs/ft/daemon/project-home-auto-stop.md` is replaced at wrap by the session-events section and a
      changelog entry.

## References

### Affected Features (Complete List)

- `docs/ft/daemon/project-home-auto-stop.md`, `docs/ft/daemon/project-concept.md`,
  `docs/ft/daemon/session-notifications.md`, `docs/ft/daemon/daemon-settings.md`

### Related Documentation

- `#automations` n2 (engine + schedules), n3 (event triggers, stop/resume actions), n4 (web list)
- `docs/dev/todo/2026-10-23-project-home-auto-stop-untracked-processes.md` — closed by this node
