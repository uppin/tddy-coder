# Changeset: the Work queue pane lists a project's automations

**Date**: 2026-12-02
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — proto contract change (new `ProjectService` RPC + generated TS); five packages (service, projects, daemon-rpc, session-web, workqueue-web); Cypress component tests

## Initial Discovery

[2026-12-02-automations-web-list-initial-discovery.md](./2026-12-02-automations-web-list-initial-discovery.md)

## Prerequisites

### — Unrelated — [`2026-11-16-session-watches-are-not-shown-on-the-web.md`](../todo/2026-11-16-session-watches-are-not-shown-on-the-web.md)

Same shape of gap (daemon state with no web view) for watches; this node follows the precedent its
partial answer set (#1091) and does not close it.

## Affected Packages

- [`tddy-service`](../../../packages/tddy-service/) — `project.proto` RPC; `unbundle_service_split.rs` registration
- [`tddy-projects`](../../../packages/tddy-projects/) — handler / service
- [`tddy-daemon-rpc`](../../../packages/tddy-daemon-rpc/) — `project/automations.rs` port over the store
- `tddy-automations` (n2) — one-line `summary()` wording for trigger and action
- [`tddy-client-web`](../../../packages/tddy-client-web/), `tddy-rust-typescript-tests` — generated TS
- [`tddy-session-web`](../../../packages/tddy-session-web/) — `useAutomations` hook, mount in `SessionWorkQueueTab`
- [`tddy-workqueue-web`](../../../packages/tddy-workqueue-web/) — `AutomationsSection` view

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-02-automations-web-list.md](../../ft/daemon/1-WIP/PRD-2026-12-02-automations-web-list.md)

## Summary

`ProjectService.ListProjectAutomations` and a read-only **Automations** section in the orchestrator's
Work queue tab, under the pending-waits indicator.

## Background

Interview 2026-12-02: read-only list in the web; placed in the Work queue pane (#1091 precedent).

## Responsibility

- RPC messages + method; handler; daemon port reading `AutomationStore::list` for the caller's OS user.
- `Trigger::summary()` / `Action::summary()` wording (owned here, in `tddy-automations`).
- `useAutomations` (polling hook) and `AutomationsSection` (rows, relative times, pending, empty, error).

## Boundaries

- No web create / edit / delete / pause.
- No change to engine semantics or the store format.

## Placement

**Streak:** `#automations` — n4 of 4
**Unit:** stack `idle-transitions` — position 4 of 4 (n1 · n2 · n3 · **n4**)
**Base:** `feature/automations/event-triggers` (n3)
**Why stacked:** reads n2's store (behaviour need). It sits above n3 only because the group n2 → {n3, n4}
is flattened into one line; n4 does not consume n3. **Flattening cost:** n4 cannot merge before n3.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n2` engine (#1097) | `AutomationStore::list`, `Automation`, `RunState`, `RunOutcome` | the port lists and maps them to proto | change the store, model or engine |
| `n3` event-triggers (#1098) | (no consumed surface) — predecessor by flattening only | its `Trigger::Event` / lifecycle actions get a summary like every variant | anything of n3's |

## Draft PR contract

First push: `ListProjectAutomations` + `ProjectAutomation` / `AutomationLastRun` / `AutomationPendingRun`
in `project.proto` (TS regenerated in `tddy-client-web` and `tddy-rust-typescript-tests`); the
`ProjectHost::list_project_automations` port method with its service/test-stub/`TestDaemon` plumbing;
`ProjectRpcHandler::automations` and `list_project_automations_at_project_coordinate` answering
`unimplemented` (`// TODO(web-list)`); the unbundle residual/project method lists (29 / 11);
`Trigger::summary` / `Action::summary` in `tddy-automations/src/summary.rs` (`todo!`);
`AutomationsSection` + `AutomationView` types exported from `tddy-workqueue-web` (renders nothing);
`useAutomations` in `tddy-session-web` (answers empty); not yet mounted in `SessionWorkQueueTab`. The
failing tests below.

## Green wave

**Wave:** 2 of 2 (n2 moved to wave 1 in pass 2: its edge from n1 is surface only)
**Greenable independently:** no — its daemon test lists automations n2's store created.
**Concurrent with:** n3 (no edge between them)
**Blocks:** —

    n1 → n2 ⇒ n3      n2 ⇒ n4      (flattened: n3 · n4; waves along the line 1 1 2 2)

## Scope

- [ ] Proto + generated TS + unbundle registration
- [ ] Handler + daemon port
- [ ] `summary()` wording for every trigger and action variant
- [ ] Hook + section + mount
- [ ] Docs: `automations.md` § On the web; web doc for the Work queue tab

## Technical Changes

### State A (Current)

#1091's pending waits: `ListPendingWaits` in `project.proto`, `tddy-projects` handler,
`tddy-daemon-rpc/src/project/pending_waits.rs`, `usePendingWaits.ts`, `PendingWaitsIndicator.tsx` mounted in
`SessionWorkQueueTab.tsx`. No automations RPC.

### State B (Target)

`ListProjectAutomations` mirrors `ListPendingWaits` end to end; `AutomationsSection` renders under the
indicator.

### Delta

Per *Affected Packages*.

## Implementation Milestones

- [ ] RPC green (daemon acceptance)
- [ ] Section green (Cypress component)
- [ ] Pane mount green

## Testing Plan

Daemon acceptance on the in-process host (`project_automations_rpc_acceptance.rs`); Cypress component
tests with `mountWithRpc` + `anInMemoryRpcBackend` for the section and the pane mount; `summary()` unit
tests. Run only the specs under change (never the full Cypress suite locally).

## Acceptance Tests

### tddy-daemon-rpc

`packages/tddy-daemon-rpc/tests/project_automations_rpc_acceptance.rs`
- `a_projects_automations_are_listed_with_their_run_state`
- `another_users_automations_are_not_listed`
- `an_unknown_project_lists_none`

### tddy-automations

`packages/tddy-automations/tests/automation_summary_unit.rs`
- `every_trigger_reads_as_one_line`
- `every_action_names_its_target`

(The unbundle tripwire `tddy-service/tests/unbundle_service_split.rs` and `tddy-projects` stay green
with the RPC registered.)

### tddy-workqueue-web

`packages/tddy-workqueue-web/cypress/component/AutomationsSectionAcceptance.cy.tsx`
- `shows a row per automation with its trigger, action, next and last run`
- `shows a pending run as waiting for its target to become idle`
- `dims a disabled automation`
- `says there are no automations`
- `shows the error when the list cannot be read`

### tddy-session-web

`packages/tddy-session-web/cypress/component/WorkQueuePaneAutomations.cy.tsx`
- `the work queue tab lists the project's automations under the pending waits`

## Technical Debt & Production Readiness

**Contract push (2026-12-02), scoped:** `tddy-automations --test automation_summary_unit` — 11 failing
(`todo!`); `tddy-daemon-rpc --test project_automations_rpc_acceptance` — 3 failing (n2's store);
`tddy-service --test unbundle_service_split`, `tddy-projects` — green; Cypress
`AutomationsSectionAcceptance.cy.tsx` 5 failing, `WorkQueuePaneAutomations.cy.tsx` 1 failing (nothing
rendered). `scripts/generated-code.sh check` clean.

## Decisions & Trade-offs

- **Daemon-worded summaries**: one wording shared by the web and (later) tools; the web does not parse cron.
- **Polling like pending waits**: no new stream; consistent with #1091.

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

- [x] Record initial discovery (`2026-12-02-automations-web-list-initial-discovery.md`)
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

- PR: [#1099](https://github.com/uppin/tddy-coder/pull/1099) · n1 #1096 `feature/automations/idle-transitions` · n2 #1097 `feature/automations/engine` · n3 #1098 `feature/automations/event-triggers`
