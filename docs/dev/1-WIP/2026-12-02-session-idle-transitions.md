# Changeset: sessions report idle/active transitions as events; main is no longer auto-stopped

**Date**: 2026-12-02
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — five crates; a notification-contract change (two bus sources, two watch kinds); deletes a shipped mechanism and its suites; unit + in-process acceptance tests only

## Initial Discovery

[2026-12-02-session-idle-transitions-initial-discovery.md](./2026-12-02-session-idle-transitions-initial-discovery.md)

## Prerequisites

### ✅ RESOLVED HERE — Project-home auto-stop cannot stop an untracked session process — [`2026-10-23-project-home-auto-stop-untracked-processes.md`](../todo/2026-10-23-project-home-auto-stop-untracked-processes.md)

The entry is about the reaper's reach; this node deletes the reaper. The stop action `#automations` n3
adds has `TerminateSession`'s reach (held sessions only) and records that as its own known limitation.

### — Unrelated — [`2026-10-23-project-home-running-heuristic.md`](../todo/2026-10-23-project-home-running-heuristic.md)

Replace-main's stop of an un-held previous main; not touched.

### ⚠ DURING — `packages/tddy-daemon/docs/code-issues/complexity-mount-host-build-session-host.md`

This node removes one line (`self.tasks.project_home_reaper = …`) from `mount_host.rs`; it must not add
any. Unclaimed.

`tddy-session-lifecycle/docs/code-issues/oversized-file-connection-service.md` — the host entry point
`reap_idle_project_home_sessions` is removed from `handler_state.rs`, not added to. Unclaimed.

## Affected Packages

- [`tddy-agent-launch`](../../../packages/tddy-agent-launch/) — `project_home_idle.rs` deleted
- [`tddy-session-lifecycle`](../../../packages/tddy-session-lifecycle/) — host entry point and two suites deleted
- [`tddy-daemon`](../../../packages/tddy-daemon/) — reaper task removed, retired-key warning logged
- [`tddy-daemon-kernel`](../../../packages/tddy-daemon-kernel/) — two notification sources; retired key
- [`tddy-session-activity`](../../../packages/tddy-session-activity/) — transition detection; two watch kinds
- [`tddy-tool-engine`](../../../packages/tddy-tool-engine/) — `WATCH_KINDS`
- [`tddy-telegram-control`](../../../packages/tddy-telegram-control/) — its exhaustive source match skips the two transitions

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-02-session-idle-transitions.md](../../ft/daemon/1-WIP/PRD-2026-12-02-session-idle-transitions.md)
- [docs/ft/daemon/project-home-auto-stop.md](../../ft/daemon/project-home-auto-stop.md) (retired at wrap)
- [docs/ft/daemon/project-concept.md](../../ft/daemon/project-concept.md) § Watching sessions

## Summary

Remove the project-home idle reaper and turn the idle logic into an event source: every
`ReportSessionStatus` that crosses the active/idle line publishes `became_active` / `became_idle`, which
the project log records and watches match as two new kinds. The automations engine (n2, n3) consumes
them; stopping an idle main becomes an opt-in automation (n3).

## Background

See the PRD. Operator decisions of 2026-12-02 (interview): remove, not default-off; the retired key loads
with a warning; transitions are visible as watch kinds; `Started` emits `became_idle`; the reaper's files
may be deleted.

## Responsibility

- The single active/idle predicate and the transition function (`tddy_session_activity::idle_transitions`).
- Publishing `BecameIdle` / `BecameActive` from the `ReportSessionStatus` handler.
- `WatchKind::{BecameIdle, BecameActive}` end to end (parse, `ALL`, `of`, `WATCH_KINDS`, tool schema,
  `tddy-tools monitor --kinds`).
- Keeping both sources off the operator surfaces.
- Removing the reaper (module, host entry, task, wiring, suites) and retiring `project_home.idle_stop_secs`.

## Boundaries

- No automations: no engine, store, tools or actions (n2, n3).
- No change to the idle wake's own predicate beyond agreeing on statuses.
- No web surface for transitions.
- No pid-verified stop of anything.

## Placement

**Streak:** `#automations` — n1 of 4
**Unit:** stack `idle-transitions` — position 1 of 4 (**n1** · n2 · n3 · n4)
**Base:** `master`
**Why stacked:** n2 consumes `became_idle` (behaviour) to release pending runs; n3 and n4 sit above n2.

## Dependencies

None — stack root.

## Draft PR contract

The first push of this PR publishes:

- `packages/tddy-session-activity/src/idle_transitions.rs`: `ActivityPhase { Active, Idle, Gone }`,
  `phase_of(Option<&str>) -> ActivityPhase`, `IdleTransition { BecameIdle, BecameActive }`
  (+ `watch_kind_name()`), `transition(previous: Option<&str>, reported: &str) -> Option<IdleTransition>`
  — bodies `todo!` with `// TODO(idle-transitions): implement`.
- `SessionNotificationSource::{BecameIdle, BecameActive}` and
  `SessionNotificationSource::reaches_the_operator(self) -> bool` (`TODO`) in `tddy-daemon-kernel`.
- `WatchKind::{BecameIdle, BecameActive}` with their `as_str` names; `ALL`/`of`/`WATCH_KINDS` not yet
  extended (`TODO`).
- `DaemonConfig::retired_key_warnings(&self) -> Vec<String>` (`TODO`). `ProjectHomeConfig::idle_stop_secs`
  stays `u64` at this push (the reaper still reads it); making it `Option<u64>` is the implementation.
- The arms every exhaustive `SessionNotificationSource` match needs: `streams.rs` (no wire form),
  the log's `SourceDto` (both directions), Telegram (`false`), `WatchKind::of` (`None`, `TODO`).
- Failing tests listed under *Acceptance Tests*.

The reaper is still present at this push; deleting it is the implementation.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes — every test drives this node's own handler, matcher and config.
**Concurrent with:** n2 (#1097) — revised in pass 2: n2's tests need only this node's published surface
(the two sources and kinds), not its behaviour.
**Blocks:** nothing's green; n2 must still **merge after** this node (in production its pending runs are
released by the `became_idle` records this node publishes).

    n1 → n2 ⇒ n3      n2 ⇒ n4      (flattened: n3 · n4; waves along the line 1 1 2 2)

## Scope

- [ ] Transition function + phase predicate
- [ ] Publish transitions from `report_session_status_impl` (previous status from the pre-write metadata)
- [ ] Two bus sources; `reaches_the_operator`; drawer / Telegram / desktop / `ReadProjectNotifications` use it
- [ ] Two watch kinds end to end (+ `tddy-tools monitor --kinds`)
- [ ] `project_home.idle_stop_secs` retired: `Option<u64>`, `retired_key_warnings`, one startup warning
- [ ] Delete `project_home_idle.rs`, `reap_idle_project_home_sessions`, the reaper task + wiring, the two
      idle-stop acceptance suites (operator-approved 2026-12-02)
- [ ] Docs: PRD → `project-concept.md` § Session events, `session-notifications.md`, `daemon-settings.md`;
      retire `project-home-auto-stop.md`; changelog

## Technical Changes

### State A (Current)

- `tddy-agent-launch/src/project_home_idle.rs`: `IdleObservation` (busy ⇔ `Running`, idle since
  `updated_at`, `holds_live_watch`), pure `should_stop`, `LaunchSessions::reap_idle_project_home_sessions`
  — lists every mapped user's sessions directory, keeps active `project-home` sessions, holds off for a
  live watch, stops through `CliSessionManager::stop_session`, waits 5 s for exit.
- `tddy-session-lifecycle/.../handler_state.rs:296` `DaemonSessionHost::reap_idle_project_home_sessions`.
- `tddy-daemon/src/runtime/tasks.rs` `spawn_project_home_reaper` every 30 s; wired in `mount_host.rs:382`.
- `tddy-daemon-kernel/src/config/sections.rs` `ProjectHomeConfig { idle_stop_secs: u64 }` default 600.
- `report_session_status_impl` (`tddy-session-activity/src/service/hook_reports.rs:161`) writes the status
  and publishes one notification; no transition is computed.
- Two idle definitions: reaper (`Running`), idle wake (`Running`/`ExecutingTool` mid-turn).
- `WatchKind` has 11 kinds; `WATCH_KINDS` mirrors it.

### State B (Target)

- No idle reaper anywhere. `idle_stop_secs` parses as `Option<u64>`; `retired_key_warnings()` names it;
  the daemon logs each warning once at startup.
- `idle_transitions::transition(previous, reported)`:

  | previous \ reported | `Started` | `Running` / `ExecutingTool` | `WaitingForInput` / `Done` | `Ended` |
  |---|---|---|---|---|
  | none / `Ended` | became_idle | became_active | became_idle | — |
  | `Started` / `WaitingForInput` / `Done` (idle) | — | became_active | — | — |
  | `Running` / `ExecutingTool` (active) | became_idle | — | became_idle | — |

- The handler publishes the transition (if any) **after** its existing notification, as source
  `BecameIdle` / `BecameActive`, carrying the reported `activity_status`.
- `WatchKind::of` maps the two sources; `ALL` has 13 kinds; `WATCH_KINDS` likewise.
- `reaches_the_operator()` is false for the two new sources and for the existing session-own ones; the
  operator surfaces call it.

### Delta

#### tddy-session-activity
New `idle_transitions.rs`; `hook_reports.rs` publishes transitions; `matcher.rs` kinds; operator-surface
filters switch to `reaches_the_operator`.

#### tddy-daemon-kernel
`session_notification.rs` sources + predicate; `config/sections.rs` + `config.rs` retired key.

#### tddy-tool-engine
`WATCH_KINDS` (13).

#### tddy-agent-launch / tddy-session-lifecycle / tddy-daemon
Deletions listed in *Scope*; startup warning in `tddy-daemon` runtime start.

## Implementation Milestones

- [ ] Transition fn green (unit)
- [ ] Handler publishes (acceptance)
- [ ] Watch kinds + tool schema green
- [ ] Operator surfaces skip transitions
- [ ] Retired key warning green
- [ ] Reaper removed; scoped build/test of all six crates

## Testing Plan

### Testing Strategy

Unit for the pure transition table; in-process acceptance through the real `ActivityServiceImpl` over a
temp session dir with a recording bus (the `pending_question_capture_acceptance.rs` harness); unit for
the watch matcher on records; config unit on YAML. No daemon process, no LiveKit.

### Coverage Requirements

Every cell of the State B table; both new kinds through `parse`, `of` and the tool schema; the retired
key present and absent.

## Acceptance Tests

### tddy-session-activity

`packages/tddy-session-activity/tests/idle_transition_events_acceptance.rs`
- `a_turn_starting_publishes_became_active`
- `a_turn_ending_publishes_became_idle_beside_its_done_notification`
- `a_session_coming_up_publishes_became_idle`
- `a_report_that_stays_active_publishes_no_transition`
- `a_report_that_stays_idle_publishes_no_transition`
- `an_ended_agent_publishes_no_transition`

- `a_full_turn_publishes_active_then_idle`

(The three "no transition" cases already pass at the contract push: they guard against over-emission.)

`packages/tddy-session-activity/tests/idle_transitions_unit.rs`
- `transition_follows_the_active_idle_line` (rstest, 17 cases over the State B table)
- `a_phase_is_active_only_while_mid_turn` (rstest), `a_session_that_never_reported_is_idle`
- `a_transition_is_named_as_its_watch_kind` (rstest)

`packages/tddy-session-activity/tests/idle_transition_watch_kinds_acceptance.rs` — the real project log on a bus
- `the_two_transition_kinds_are_watch_kinds` (rstest)
- `a_childs_transitions_are_kept_in_the_project_log_as_their_kinds`
- `transition_records_do_not_reach_the_operator` (guard — passes at the contract push, since nothing is recorded yet)
- `a_transition_source_does_not_reach_the_operator` (rstest), `an_activity_status_still_reaches_the_operator`

### tddy-daemon-kernel

`packages/tddy-daemon-kernel/tests/retired_project_home_key.rs`
- `a_config_with_idle_stop_secs_loads_and_names_the_retired_key`
- `a_config_with_an_empty_project_home_section_has_no_retired_key_warning`
- `a_config_without_it_has_no_retired_key_warning`

### tddy-tool-engine

`packages/tddy-tool-engine/tests/project_home_watch_tools.rs` (added)
- `create_session_watch_offers_the_transition_kinds`
- `create_hands_the_port_the_transition_kinds_it_named`

## Technical Debt & Production Readiness

**Baseline (2026-12-02, `origin/master` 59719dbbe), scoped:** `cargo test -p tddy-session-activity
-p tddy-daemon-kernel -p tddy-tool-engine` — 1074 passed, 0 failed. Pre-existing, not this node's:
`cargo clippy -p tddy-session-activity -- -D warnings` fails on an unused import at
`packages/tddy-session-activity/src/session_deletion.rs:10` (`use tddy_fs::Fs as _;`), which also
blocks strict clippy of every crate that builds it. No new warning at the contract push.

## Decisions & Trade-offs

- **Event at the handler, not a poller**: both statuses are in hand at the one place every hook (local or
  followed remote) arrives; a poller would add latency and a second idle clock.
- **Two sources, not one source with a field**: adding a field to `SessionNotification` touches every
  constructor in the workspace; two sources touch matches only.
- **`reaches_the_operator` instead of widening `is_a_sessions_own`**: transitions are about the watched
  session, not owned by it; the operator predicate is what the surfaces actually need.
- **Delete, not keep default-off**: operator decision; a dead knob invites resurrection.

## Refactoring Needed

### From @ft-dev (Acceptance Test Creation)
### From @red (TDD Red Phase)
### From @validate-changes (Change Validation)
### From @validate-tests (Test Quality)
### From @prod-ready (Production Readiness)
### From @analyze-clean-code (Code Quality)
### From @refactor (Completed Refactorings)

## Validation Results

### Change Validation (@validate-changes)
### Test Validation (@validate-tests)
### Production Readiness (@prod-ready)
### Code Quality (@analyze-clean-code)

## TODO

- [x] Record initial discovery (`2026-12-02-session-idle-transitions-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (approved 2026-12-02)
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap

## References

- PR: [#1096](https://github.com/uppin/tddy-coder/pull/1096)
- Streak: n2 #1097 `feature/automations/engine`, n3 `feature/automations/event-triggers`, n4 `feature/automations/web-list`
