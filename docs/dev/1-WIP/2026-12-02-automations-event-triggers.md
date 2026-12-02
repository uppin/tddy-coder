# Changeset: event-triggered automations with delay, and stop/resume actions

**Date**: 2026-12-02
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — two crates (`tddy-automations`, `tddy-daemon-rpc`); ordering semantics (delayed runs, re-arm, cancel, restart); tool schema widening; integration tests on the in-process host

## Initial Discovery

[2026-12-02-automations-event-triggers-initial-discovery.md](./2026-12-02-automations-event-triggers-initial-discovery.md)

## Prerequisites

### ℹ ANSWERED — [`2026-10-23-project-home-auto-stop-untracked-processes.md`](../todo/2026-10-23-project-home-auto-stop-untracked-processes.md)

Closed by n1 (the reaper is gone). This node's `stop_session` has `TerminateSession`'s reach: a session
alive but not held is not active and is recorded `skipped {target_stopped}` — a known limitation stated in
`automations.md`, not a reopening of the entry.

## Affected Packages

- `tddy-automations` (n2's crate) — event trigger, delayed runs, two actions
- [`tddy-tool-engine`](../../../packages/tddy-tool-engine/) — wider `trigger` / `action` schemas
- [`tddy-daemon-rpc`](../../../packages/tddy-daemon-rpc/) — stop / resume ports impl; feed every log record

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-02-automations-event-triggers.md](../../ft/daemon/1-WIP/PRD-2026-12-02-automations-event-triggers.md)

## Summary

Automations triggered by session events (watch kinds, incl. `became_idle` / `became_active`), optionally
delayed and cancelled by a later event of the same session, plus `stop_session` and `resume_session`
actions — so "stop main 10 minutes after it goes idle" is an automation.

## Background

Interview 2026-12-02: "became_idle + delay" (cancelled by `became_active`) is the shape of the retired
reaper; stop/resume are wanted actions.

## Responsibility

- `Trigger::Event { kinds, session_ids, delay_secs, cancel_on }` with validation and the `cancel_on`
  default.
- Delayed runs (`Automation::armed: Vec<ArmedRun { session_id, due_at_unix_ms }>` — on the automation,
  not on n2's `RunState`, so n2's `RunState` literals stay as n2 wrote them): arm, re-arm, cancel,
  persist, skip-when-missed.
- `Action::StopSession`, `Action::ResumeSession { text? }`; `SkipReason::AlreadyRunning`; ports
  `stop_session`, `resume_session` on `AutomationPorts` and their daemon impl.
- The event feed carries every log record kind an event trigger may ask for, not only `became_idle`.

## Boundaries

- No new watch kinds or transitions (n1).
- Does not change n2's time triggers, delivery actions, pending semantics or limits.
- No web (n4). No "the session of the event" placeholder target (TODO).

## Placement

**Streak:** `#automations` — n3 of 4
**Unit:** stack `idle-transitions` — position 3 of 4 (n1 · n2 · **n3** · n4)
**Base:** `feature/automations/engine` (n2)
**Why stacked:** extends n2's `Trigger`, `Action`, store and engine (surface and behaviour).

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` idle-transitions | `became_idle` / `became_active` records and kinds | default `cancel_on`; acceptance drives main's `Done` / `Running` reports | add kinds or change transitions |
| `n2` engine | `Automation`, `Trigger`, `Action`, `RunState`, `AutomationStore`, `AutomationEngine::{tick, on_session_event}`, `AutomationPorts`, the four tools, runner + event feed | adds variants / fields / port methods; reuses store, tick and tools | change n2's semantics, limits, tool names or the runner cadence |

## Draft PR contract

The first push publishes `Trigger::Event { kinds, session_ids, delay_secs, cancel_on }`,
`Trigger::cancel_on_kinds` (`todo!`), `ArmedRun`, `Automation::armed`, `Action::{StopSession,
ResumeSession { text? }}` (with their `target_session_id` arms), `SkipReason::AlreadyRunning`,
`AutomationPorts::{stop_session, resume_session}` (default `Err(NO_LIFECYCLE_ACTIONS)`), and the failing
tests below. The engine's handling lives in n2's `todo!` bodies, which this node extends once n2 is green
(`// TODO(event-triggers)` marks the doc of `on_session_event`). The tool schemas are not widened yet.

## Green wave

**Wave:** 2 of 2 (n2 moved to wave 1 in pass 2: its edge from n1 is surface only)
**Greenable independently:** no — needs n2's engine and store behaviour (and n1's records for the
daemon-level case).
**Concurrent with:** n4 (both need only n2; they are serialized by the flattened line, not by an edge)
**Blocks:** — (n4 sits above it only because a stack is linear)

    n1 → n2 ⇒ n3      n2 ⇒ n4      (flattened: n3 · n4; waves along the line 1 1 2 2)

## Scope

- [ ] Event trigger model + validation (excluded kinds, required sessions, delay bound, `cancel_on` default)
- [ ] Arm / re-arm / cancel / fire delayed runs; immediate when `delay_secs == 0`
- [ ] Persist armed runs; skip ones missed while down
- [ ] `stop_session`, `resume_session` actions + ports impl
- [ ] Event feed delivers every eligible record kind
- [ ] Tool schemas widened
- [ ] Docs: `automations.md` § Event triggers, § Lifecycle actions; known limitation; TODO for event-session target

## Technical Changes

### State A (Current)

After n2: automations with `cron` / `interval` triggers and `send_turn` / `post_message` actions; the
engine is told `became_idle` events only (to release pending runs).

### State B (Target)

`on_session_event(event, now)`: for each enabled event-triggered automation whose `kinds` ∋ event kind and
`session_ids` ∋ event session → arm (or re-arm) `due = now + delay`; `delay == 0` → run now. Any armed run
of that session whose automation's `cancel_on` ∋ event kind → removed. `tick(now)` fires armed runs whose
`due ≤ now`. On reopen, armed runs with `due < now` are dropped. Stop / resume run whatever the target's
activity; delivery actions keep n2's pending rule.

### Delta

Per *Affected Packages*.

## Implementation Milestones

- [ ] Model + validation green
- [ ] Engine arm/cancel/fire green
- [ ] Stop/resume ports green
- [ ] Daemon acceptance green; scoped build/test

## Testing Plan

Engine tests with explicit `now` and a recording ports double; store reopen tests over a tempdir; one
daemon-level acceptance on the in-process host reproducing the retired reaper as an automation.

## Acceptance Tests

### tddy-automations

`packages/tddy-automations/tests/automation_event_trigger_acceptance.rs`
- `an_idle_session_is_stopped_after_the_delay`
- `becoming_active_before_the_delay_cancels_the_stop`
- `a_repeated_event_restarts_the_delay`
- `an_event_trigger_without_delay_runs_on_the_event`
- `an_armed_run_survives_reopening_the_store`
- `an_armed_run_missed_while_closed_is_skipped`
- `an_event_of_another_session_or_kind_does_not_arm_it`
- `cancel_on_defaults_to_became_active_for_an_idle_trigger_alone` (rstest)
- `an_event_trigger_that_could_not_run_is_refused_naming_why` (rstest: the four excluded kinds, an unknown
  kind, no kinds, no sessions, a delay above a day)

Shared builders and the stop/resume-recording ports double: `tests/lifecycle_support/mod.rs` (n2's
`tests/support/mod.rs` is reused, not edited).

`packages/tddy-automations/tests/automation_lifecycle_actions_acceptance.rs`
- `stop_session_stops_a_running_target_whatever_its_activity`
- `stop_session_of_a_stopped_target_is_skipped`
- `resume_session_resumes_a_stopped_target_with_its_text`
- `resume_session_of_a_running_target_is_skipped_as_already_running`

### tddy-daemon-rpc

`packages/tddy-daemon-rpc/tests/project_home_automation_events_acceptance.rs` — real `ExecuteTool` calls;
main's events handed to the host's engine as its feed hands them
- `mains_became_idle_arms_the_stop_an_orchestrator_asked_for`
- `main_becoming_active_before_then_disarms_it`
- `the_armed_stop_runs_when_due_and_finds_a_main_with_no_live_agent_stopped`

### tddy-tool-engine

`packages/tddy-tool-engine/tests/automation_event_tools.rs`
- `create_and_update_offer_event_triggers`
- `create_and_update_offer_the_stop_and_resume_actions`

## Technical Debt & Production Readiness

**Contract push (2026-12-02), scoped:** `tddy-automations` event + lifecycle suites — 23 failing (19 on
n2's `AutomationStore::open`, 4 on this node's `cancel_on_kinds`); tool-engine `automation_event_tools`
— 2 failing; daemon-rpc `project_home_automation_events_acceptance` — 3 failing on n2's store. Every one
needs n2 green first (behaviour need, as planned).

## Decisions & Trade-offs

- **`cancel_on` default only for a `became_idle`-only trigger**: it reproduces the reaper's semantics
  without surprising other kinds.
- **Stop/resume not deferred**: a deferred stop is exactly an event trigger; deferring both ways would be
  two ways to say one thing.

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

- [x] Record initial discovery (`2026-12-02-automations-event-triggers-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (operator: "finish the rest without stopping", 2026-12-02)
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

- PR: [#1098](https://github.com/uppin/tddy-coder/pull/1098) · n1 #1096 `feature/automations/idle-transitions` · n2 #1097 `feature/automations/engine` · n4 `feature/automations/web-list`
