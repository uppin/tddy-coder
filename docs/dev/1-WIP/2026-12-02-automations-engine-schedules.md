# Changeset: orchestrators schedule turns and messages with cron and interval automations

**Date**: 2026-12-02
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 5 — new crate + new external dependency (`croner`); persistence (per-project JSON store); ordering semantics (pending-until-idle, coalescing, restart); tool contract across `tddy-tool-engine` / `tddy-daemon-rpc` / `tddy-tools`; daemon runtime wiring

## Initial Discovery

[2026-12-02-automations-engine-schedules-initial-discovery.md](./2026-12-02-automations-engine-schedules-initial-discovery.md)

## Prerequisites

### ⚠ DURING — `packages/tddy-daemon-rpc/docs/code-issues/complexity-exec-tool-ports-list-exec-tools.md`

The four automation tools are listed through the same function; add them as one `extend` of a
`automation_tool_defs()` list, never as inline branches. Unclaimed.

### ⚠ DURING — `packages/tddy-daemon/docs/code-issues/complexity-mount-host-build-session-host.md`

Starting the engine adds wiring to `build_session_host`; put it behind one helper call. Unclaimed.

### ⚠ DURING — `packages/tddy-session-lifecycle/docs/code-issues/oversized-file-connection-service.md`

Any host accessor for the engine goes in a new `svc_automations_wiring.rs` (as `svc_session_watches_wiring.rs`),
not in `connection_service.rs`. Unclaimed.

## Affected Packages

- **new** `tddy-automations` — model, validation, schedule, store, engine, ports
- [`tddy-tool-engine`](../../../packages/tddy-tool-engine/) — tool defs, JSON port, `read_only.rs`
- [`tddy-daemon-rpc`](../../../packages/tddy-daemon-rpc/) — dispatch, tool port impl, action ports impl
- [`tddy-tools`](../../../packages/tddy-tools/) — exec-tool admission
- [`tddy-session-lifecycle`](../../../packages/tddy-session-lifecycle/) — host wiring (`svc_automations_wiring.rs`)
- [`tddy-daemon`](../../../packages/tddy-daemon/) — runner task

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-02-automations-engine-schedules.md](../../ft/daemon/1-WIP/PRD-2026-12-02-automations-engine-schedules.md)
- New at wrap: `docs/ft/daemon/automations.md`

## Summary

A daemon-run automations engine: per-project automations (trigger + action) created and managed by
orchestrators through four tools; time triggers (`cron` in host local time, `interval`); delivery actions
(`send_turn`, `post_message`) that wait for the target's `became_idle` when it is busy.

## Background

Interview 2026-12-02: project-scoped, any orchestrator manages; per host, local targets; missed runs
skipped; host local time; busy target ⇒ pending until `became_idle`; stopped ⇒ skipped; `croner`
approved.

## Responsibility

- Crate `tddy-automations`: `Automation`, `Trigger::{Cron, Interval}`, `Action::{SendTurn, PostMessage}`,
  `RunState`, `RunOutcome`, validation and limits, `next_run_after`, `AutomationStore` (per-project
  `automations.json`), `AutomationEngine` (`tick`, `on_session_event`), `AutomationPorts`, the runner loop.
- Tools `CreateAutomation`, `ListAutomations`, `UpdateAutomation`, `DeleteAutomation` (defs, JSON port,
  dispatch, admission, read-only listing).
- Daemon wiring: the engine is fed `became_idle` from the project log and ticked by a runner task.

## Boundaries

- No event triggers, no `delay_secs` / `cancel_on`, no `stop_session` / `resume_session` (n3). The
  `Trigger` and `Action` enums are `#[non_exhaustive]`-free but n3 adds variants — design the serde tags so
  adding one is additive.
- No web RPC or view (n4).
- No cross-host targets (TODO recorded at wrap).
- Does not change `SendSessionMessage` / `PostSessionMessage` semantics.

## Placement

**Streak:** `#automations` — n2 of 4
**Unit:** stack `idle-transitions` — position 2 of 4 (n1 · **n2** · n3 · n4)
**Base:** `feature/automations/idle-transitions` (n1)
**Why stacked:** a pending run is released by n1's `became_idle` record (behaviour need).

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` idle-transitions (#1096) | `SessionNotificationSource::BecameIdle`, `WatchKind::BecameIdle` (`"became_idle"`), `idle_transitions::phase_of` | the daemon's event feed forwards `BecameIdle` records to `AutomationEngine::on_session_event`; the daemon's `target_state` derives Busy/Idle from `phase_of` | add or change a source, kind or the phase predicate |

**Surface only.** No test of this node exercises n1's behaviour: the engine's tests feed `SessionEvent`s
to a recording ports double, and the daemon-level skip test's target holds no live agent (so `phase_of`
is not reached). In production the release needs n1 green — that is a merge-order fact (n1 merges
first), not a green-wave one.

## Draft PR contract

The first push of this PR publishes:

- `packages/tddy-automations/` (workspace member): `model.rs` (types above, serde `tag = "kind"`,
  `rename_all = "snake_case"`), `limits.rs` (`MAX_AUTOMATIONS_PER_PROJECT = 32`, `MIN_INTERVAL_SECS = 60`,
  `MAX_INTERVAL_SECS = 604_800`, `MAX_TEXT_BYTES = 8192`), `error.rs` (`AutomationError`),
  `schedule.rs` (`next_run_after(&Trigger, after_unix_ms, anchor_unix_ms) -> Result<u64, AutomationError>`),
  `store.rs` (`AutomationStore::open(data_dir)`, `create`, `list`, `get`, `update`, `delete`,
  `record_run`), `engine.rs` (`TargetState`, `SessionEvent`, `AutomationPorts`, `AutomationEngine::{new,
  tick, on_session_event}`, `RunReport`) — bodies `todo!` with `// TODO(engine): implement`.
- `croner = "5"` (5.0.1 through the local crates proxy).
- `packages/tddy-tool-engine/src/automation_tools.rs`: names, `AUTOMATION_TOOL_NAMES`,
  `is_automation_tool`, `automation_tool_defs()` (the published schemas — real), `AutomationToolPort`
  (typed: `NewAutomation`, `AutomationPatch`; default methods refuse `NO_AUTOMATIONS`),
  `execute_automation_tool` (`todo!`). Not yet in the project-home catalog or the dispatch chain.
- `tddy-session-lifecycle`: `DaemonSessionHost::{with_automations, automations}`
  (`svc_automations_wiring.rs`; one field in `connection_service.rs`, one line in `svc_host_builders.rs`).
- `tddy-daemon-rpc`: `RpcHandlers::automation_engine() -> Option<Arc<AutomationEngine>>` (`todo!`);
  test support `a_host_running_automations`.
- Failing tests listed under *Acceptance Tests*.

## Green wave

**Wave:** 1 of 2 (revised in pass 2 from 2 of 3 — see *Dependencies*: the edge from n1 is surface only)
**Greenable independently:** yes — every test drives this node's own crate, tools and handlers, with doubles
for delivery; n1's surface (sources, kinds) is published on its branch.
**Concurrent with:** n1 (#1096)
**Blocks:** n3 (extends `Trigger`/`Action` and the engine), n4 (reads the store).

    n1 → n2 ⇒ n3      n2 ⇒ n4      (flattened: n3 · n4; waves along the line 1 1 2 2)

## Scope

- [ ] Crate skeleton + `croner` dependency
- [ ] Model + validation + limits
- [ ] `next_run_after` (cron local time, interval anchored)
- [ ] Store: atomic per-project JSON, reload, missed runs skipped on load
- [ ] Engine: due → idle run / pending / skipped; coalescing; release on `became_idle`; disabled drops pending
- [ ] Ports impl in `tddy-daemon-rpc` over `ProjectHomeTurnPort::send_session_message` and `post_message`
- [ ] Tools: defs, JSON port, dispatch, admission, `read_only.rs`
- [ ] Runner task (1 s tick) + event feed from the project log; host wiring
- [ ] Docs: `automations.md` (PRD), `project-concept.md` § Project-home tools; changelog; cross-host TODO

## Technical Changes

### State A (Current)

No automations. Orchestrator tools follow the `project_home_watch_tools.rs` pattern (defs + JSON port in
`tddy-tool-engine`, dispatch chain in `tddy-daemon-rpc/src/exec_tool/project_home.rs:402`, impl in
`exec_tool/*`). Delivery exists as `ProjectHomeTurnPort::send_session_message` (refuses stopped, no
`turn_input`, pending question) and `session_messages.rs::post_message`. Watches keep per-project state in
`<data dir>/projects/<id>/session-watches.json`. After n1, `became_idle` records exist in the project log.

### State B (Target)

```
tddy-tools ──ExecuteTool──▶ daemon-rpc DaemonProjectHome
                              └─ automation_tools (tool-engine JSON) ─▶ AutomationStore (tddy-automations)
runner task (1 s) ─▶ AutomationEngine::tick(now) ─▶ AutomationPorts (daemon-rpc impl)
project log record (became_idle) ─▶ AutomationEngine::on_session_event ─▶ pending run released
```

Run decision when due: `TargetState::Idle` → action; `Busy` (active or waiting on an answer) → pending
(coalesce if already); `Stopped` → `skipped {target_stopped}`; port `Err(e)` → `failed {e}`.

### Delta

Per *Affected Packages*.

## Implementation Milestones

- [ ] `tddy-automations` unit + store tests green
- [ ] Engine tests green
- [ ] Tool-engine tests green
- [ ] Daemon-rpc acceptance green
- [ ] Runner wired; scoped build/test of all touched crates

## Testing Plan

### Testing Strategy

- **tddy-automations**: pure schedule tests at fixed instants (cron in a fixed `TZ` set in the test
  process is not possible per test, so cron tests assert on `chrono::Local`-constructed instants and the
  expression's own local fields); store tests over a tempdir; engine tests with a recording
  `AutomationPorts` double and explicit `now` — no wall clock, no sleeps.
- **tddy-tool-engine**: schema and argument-parsing tests on the tool defs with a port double.
- **tddy-daemon-rpc**: acceptance through real `ExecuteTool` calls on the in-process host (`tests/support`),
  plus one delivery path (`post_message` lands in the inbox) and the `became_idle` release.

## Acceptance Tests

### tddy-automations

`packages/tddy-automations/tests/automation_schedule_unit.rs`
- `an_interval_runs_every_period_from_its_anchor`
- `a_weekday_morning_cron_runs_next_on_the_next_weekday_at_nine_local`
- `an_unparsable_cron_expression_is_refused_naming_it`
- `an_interval_below_a_minute_or_above_a_week_is_refused`

`packages/tddy-automations/tests/automation_store_acceptance.rs`
- `a_created_automation_is_listed_with_its_next_run`
- `automations_survive_reopening_the_store`
- `a_run_missed_while_closed_is_skipped_on_reopen`
- `the_thirty_third_automation_of_a_project_is_refused`
- `another_users_automations_are_not_listed`
- `updating_the_trigger_recomputes_the_next_run`
- `deleting_an_unknown_automation_is_refused_naming_it`

`packages/tddy-automations/tests/automation_engine_acceptance.rs`
- `a_due_send_turn_to_an_idle_target_is_delivered_once`
- `a_due_send_turn_to_a_busy_target_waits_for_its_became_idle`
- `a_second_due_run_while_one_is_pending_is_coalesced`
- `a_due_run_for_a_stopped_target_is_skipped`
- `a_refused_delivery_is_recorded_as_failed_with_the_refusal`
- `a_due_post_message_is_posted_from_the_creator_session`
- `a_disabled_automation_never_runs_and_drops_its_pending_run`
- `a_pending_run_survives_reopening_the_store`

### tddy-tool-engine

Also: `nothing_runs_before_it_is_due`, `another_sessions_became_idle_does_not_release_the_run`,
`a_cron_automation_runs_at_its_match` (engine); `an_interval_runs_one_period_after_it_was_set`,
`an_interval_asked_long_after_skips_the_runs_it_missed`, `a_cron_due_later_today_runs_today`,
`a_cron_asked_exactly_at_a_match_runs_at_the_following_one`, `a_trigger_within_bounds_is_accepted`
(schedule); `another_project_may_still_create_when_one_is_full`,
`any_orchestrator_of_the_project_may_update_another_ones_automation`,
`disabling_an_automation_clears_its_next_run`, `a_deleted_automation_is_gone_after_a_restart`,
`another_projects_automation_cannot_be_reached_by_its_id`, `creating_refuses_what_could_never_run` (store).

### tddy-tool-engine

`packages/tddy-tool-engine/tests/automation_tools.rs`
- `the_four_automation_tools_are_offered_with_their_schemas` (passes at the contract push: the schemas are the published surface)
- `the_automation_tools_are_offered_to_the_project_home_role`
- `create_reads_a_cron_turn_into_the_engines_types_with_the_caller_as_creator`
- `create_reads_a_disabled_interval_message`
- `create_refuses_empty_text_and_unknown_kinds_before_the_port`
- `update_hands_the_port_only_what_the_call_named`
- `list_and_delete_reach_the_port`
- `update_and_delete_require_the_automation_id`

### tddy-daemon-rpc

`packages/tddy-daemon-rpc/tests/project_home_automation_tools_acceptance.rs` — real `ExecuteTool` calls on the in-process host
- `an_orchestrator_creates_and_lists_an_automation`
- `any_orchestrator_of_the_project_manages_another_ones_automation`
- `a_session_that_is_not_an_orchestrator_is_refused`
- `a_target_in_another_project_is_refused_naming_it`
- `a_due_run_for_a_session_without_a_live_agent_is_recorded_as_skipped`

Delivery into a live agent's terminal and the `became_idle` release are specified at the engine level
(doubles); the daemon ports' delivery reuses `SendSessionMessage` / `PostSessionMessage`, whose own
suites cover the paste and the inbox.

## Technical Debt & Production Readiness

**Contract push (2026-12-02), scoped:** `cargo test -p tddy-automations` — 41 failing on the crate's own
`todo!`s; `-p tddy-tool-engine --test automation_tools` — 7 failing, 1 passing (schemas);
`-p tddy-daemon-rpc --test project_home_automation_tools_acceptance` — 5 failing on
`AutomationStore::open`. `cargo clippy -p tddy-automations --all-targets -- -D warnings` clean.

**Green (2026-12-03), scoped:** all 54 contract tests pass — `tddy-automations` 41 (schedule 17,
store 13, engine 11), `tddy-tool-engine --test automation_tools` 8,
`tddy-daemon-rpc --test project_home_automation_tools_acceptance` 5 — plus the catalog lists the
surface grew (`read_only.rs`, `exec_tool_admission.rs`, `project_home_session_tools_acceptance.rs`).
`cargo clippy` clean on `tddy-automations`, `tddy-tool-engine`, `tddy-tools`, `tddy-daemon-rpc`,
`tddy-daemon`, `tddy-session-lifecycle` — except n1's pre-existing unused import
(`tddy-session-activity/src/session_deletion.rs:10`), recorded in n1's changeset, which blocks
strict clippy of every crate that builds `tddy-session-activity`. One environmental failure in
`project_home_session_tools_acceptance` (`a_project_home_session_starts_a_claude_cli_session…`):
the start step cannot find `tddy-tools` on PATH in this worktree — pre-existing, not this node's.

**Deferred to CI:** the runner task and the bus feed (`AutomationTrigger` → runner) have no
in-process test — the engine's tick and release are tested at the engine level with explicit
`now`, the daemon-level test ticks the host's own engine; the 1 s loop itself is composition-root
wiring.

## Decisions & Trade-offs

- **Own crate** rather than inside `tddy-session-activity`: the engine is policy over events and ports, and
  n3/n4 grow it; it depends on session-activity's record types, not the reverse.
- **Explicit `now`** in `tick` / `on_session_event`: deterministic tests; the runner supplies the clock.
- **1 s runner tick** rather than sleeping to the next due: simpler with event releases and store edits;
  cost is one store read per second per host (in memory after load).
- **Complexity 5 is a boundary warning.** If red shows the node is too large, the fallback split is
  `post_message` + tools first, `send_turn` + pending second — ask before splitting.
- **One automations clock, held by the store.** The tools need a `now` to anchor a new trigger at,
  the engine acts at a `now` its caller supplies (the runner's, a test's), and a second clock would
  let them disagree. The store therefore carries the automations clock — set when it is opened,
  advanced by the engine to every `now` it acts at — and the daemon's tool port anchors at
  `store.now_unix_ms()`. In production the runner ticks every second, so the clock trails the wall
  clock by less than a tick; in tests it is exactly the `now` the host was opened at, which is what
  the acceptance answers pin.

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

**Run 2026-12-03, stack branch (base `feature/automations/idle-transitions`):**

- Stack gate: `/pr-stack-rebase` single mode run — the branch was stale (n1's green rewrote its
  history), rebased with `rebase --onto` dropping n1's three old-version commits, replaying this
  PR's three (`068146f82`, `927d5d756`, `852ebe4cb`); leak check clean — `origin/<base>..HEAD` is
  this PR's commits only. Conflicts resolved by union: `mount.rs` (n1's new trunk/codebase watch
  chain + this PR's `with_automations_opened`), `connection_service.rs` (module list, both mods
  kept).
- Builds clean after the rebase: `tddy-automations`, `tddy-tool-engine`, `tddy-daemon-rpc`,
  `tddy-daemon`; clippy clean on `tddy-automations` (strict) and warning-free on the rest but n1's
  pre-existing `session_deletion.rs` unused import.
- Re-verified green after the rebase: the 54 contract tests (automations 41, tool-engine 8,
  daemon-rpc acceptance 5).
- Stack boundary: no `todo!`/`unimplemented!` left in this PR's surface; n1's symbols
  (`phase_of`, `transition`, `watch_kind_name`, `reaches_the_operator`) consumed, not implemented;
  nothing of n3 (event triggers, `stop_session`/`resume_session`) or n4 (web RPC) present; every
  diff file is this PR's own or a shared catalog union.

### Test Validation (@validate-tests)
### Production Readiness (@prod-ready)
### Code Quality (@analyze-clean-code)

## TODO

- [x] Record initial discovery (`2026-12-02-automations-engine-schedules-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (approved 2026-12-02)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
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

- PR: [#1097](https://github.com/uppin/tddy-coder/pull/1097) · n1 #1096 `feature/automations/idle-transitions` · n3 `feature/automations/event-triggers` · n4 `feature/automations/web-list`
