# Changeset: the Work Queue pane opens with the session's hosts roster — state, shutdown with extend, disk, start/stop and live output

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — more than one package (tddy-workqueue-web, tddy-session-web, tddy-storybook), a removal of an existing UI path, in-memory RPC component tests
**Streak**: `#host-roster` 10/10 — `feature/host-roster/roster-web`
**PR**: [#1129](https://github.com/uppin/tddy-coder/pull/1129) (draft)

## Initial Discovery

[2026-12-04-host-roster-roster-web-initial-discovery.md](./2026-12-04-host-roster-roster-web-initial-discovery.md)
— Exploration 3 § 1 (web disk), § 5 (the pane, #1099 template) are the State A sources.

## Prerequisites

| Entry | Verdict |
|---|---|
| [2026-09-15-rpcservice-has-no-cancellation-surface.md](../todo/2026-09-15-rpcservice-has-no-cancellation-surface.md) | **Reference.** `WatchHostRoster` over LiveKit ignores `AbortSignal`; the hook ignores events from a stream it abandoned (as n2). |

## Affected Packages

- **tddy-workqueue-web**: `HostsRosterSection`, `HostsRosterRow`, `AddRosterHostPicker` + view types; removal of `workItemWorktreeDisk.tsx` and its use in `WorkItemRow`/`WorkQueueView`
- **tddy-session-web**: `useHostRoster` + mounting in `SessionWorkQueueTab`
- **tddy-storybook**: `src/tddy-workqueue-web/HostsRosterSection.stories.tsx`

## Related Feature Documentation

- PRD: [docs/ft/web/1-WIP/PRD-2026-12-04-host-roster-roster-web.md](../../ft/web/1-WIP/PRD-2026-12-04-host-roster-roster-web.md)
- [docs/ft/web/hosts-screen.md](../../ft/web/hosts-screen.md)

## Summary

A Hosts section at the top of the Work Queue pane: one row per roster host with kind, origin, state,
scheduled shutdown (Extend +1 h / +4 h, Cancel), Start/Stop when advertised, free disk, the live output
of a running start/stop (n2's `TaskLogView`), Add host and Remove. Work item rows lose their disk cell.

## Responsibility

- `tddy-workqueue-web`: `HostsRosterSection` (props `{ hosts: RosterHostRowView[]; candidates:
  AddableHostView[]; onAdd; onRemove; onStart; onStop; onExtend(hostId, byMs); onCancelShutdown;
  renderTaskOutput(taskRef) }`), `HostsRosterRow`, `AddRosterHostPicker`, `RosterHostRowView`,
  `AddableHostView`, `rosterRowViewOf(RosterHost)` (in `hostsRosterView.ts`), `EXTEND_STEP_MS`; test ids `hosts-roster`,
  `hosts-roster-row-<hostId>`, `…-state`, `…-shutdown`, `…-extend-1h`, `…-extend-4h`,
  `…-cancel-shutdown`, `…-start`, `…-stop`, `…-disk`, `…-remove`, `…-task-output`,
  `hosts-roster-add`.
- `tddy-session-web`: `useHostRoster(sessionId, daemonInstanceId)` (`WatchHostRoster` + the five
  actions + candidates from `ListKnownHosts`/`ListDerivedHosts`), mounted first in `SessionWorkQueueTab`.
- Removal: `workItemWorktreeDisk.tsx` (`useWorkQueueWorktreeDisk`, `WorkItemWorktreeDisk`), its use
  in `WorkItemRow`/`WorkQueueView`, `cypress/component/WorkItemWorktreeDiskAcceptance.cy.tsx`.
- Stories: Coder running with deadline, starting with live output, SSH (no actions), unreachable,
  low disk, empty roster, add picker open.

## Boundaries

- No proto/daemon change (n3, n4, n7 own the RPCs). `TaskLogView` is n2's — mounted, not changed.
- The Hosts screen and the VMs page are unchanged. The shared `LOW_FREE_SPACE_BYTES` in
  `tddy-workspace-web` stays (the worktree UI still uses it).

## Placement

**Streak:** `#host-roster` — n10 of 10
**Unit:** stack `task-log` — position 10 of 10 (n1 · … · n9 · **n10**)
**Base:** `feature/host-roster/host-tools` (n9)
**Why stacked:** compiles against n4's roster RPCs and n3's/n7's lifecycle RPCs (all in `host_pb`) and n2's
`TaskLogView`. Above n8/n9 only because the stack is a line.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n4` host-roster (#1123) | `HostService.{WatchHostRoster, AddRosterHost, RemoveRosterHost}`, `RosterHost`, `HostDisk`, `RunningTaskRef` (in `host_pb`) | the hook streams and calls them; specs answer them in memory | change the proto or the daemon |
| `n3` coder-lifecycle (#1122) | `HostService.StartHost`/`StopHost`, `HostLifecycleState`, `HostLifecycleCapabilities` | Start/Stop buttons, state labels, which actions show | — |
| `n7` coder-schedule (#1126) | `ExtendHostShutdown`, `CancelHostShutdown` | Extend / Cancel controls | add Set (no UI for an arbitrary time in this node) |
| `n2` task-output-view (#1121) | `TaskLogView` | rendered for a row's `running_task` | change it |

## Draft PR contract

First push: the components with their props and view types (empty render bodies), `useHostRoster`
signature, the pane mount, the stories, the removal of the work-item disk cell, and the failing specs
below.

## Green wave

**Wave:** 3 of 3 (by position)
**Greenable independently:** yes, once pass 2 has published n2/n3/n4/n7's surfaces — every spec runs
over `anInMemoryRpcBackend`; no daemon behaviour is exercised. It sits in wave 3 only because it is
the top of the line and merges last.
**Concurrent with:** n7, n8, n9
**Blocks:** nothing

    n1 ⇒ n3, n4, n5, n6, n8, n9      n1 → n2
    n3 ⇒ n7                          n3 → n4, n6, n8, n9, n10
    n4 ⇒ n8, n9                      n4 → n5, n10
    n5 ⇒ n9      n7 → n9, n10      n2 → n10

## Scope

- [x] Stories first (7)
- [x] `HostsRosterSection` / row / picker
- [x] `useHostRoster` + mount at the top of `SessionWorkQueueTab`
- [x] Live output inline for a running task
- [x] Remove the work-item disk cell, hook and spec

## Technical Changes

### State A

`SessionWorkQueueTab.tsx` (queue owners): `PendingWaitsIndicator`, `AutomationsSection`,
`WorkQueueView`. #1099 template (`AutomationsSection.tsx`, story, pure spec, session-web hook, pane
spec). `workItemWorktreeDisk.tsx` subscribes `WorktreeService.StreamWorktreeStats` and renders in
`WorkItemRow`.

### State B

Section order in the pane: `HostsRosterSection`, `PendingWaitsIndicator`, `AutomationsSection`,
`WorkQueueView`. Row: label · kind badge · origin ("auto · 2 sessions" / "manual") · state chip
(running/stopped/starting/stopping/failed/unreachable + reason tooltip) · "stops 18:30 · in 2 h" with
Extend +1 h / +4 h / Cancel (each only when advertised) · Start/Stop (only when advertised and
applicable to the state) · disk "412 GiB free of 1 TiB" (low in the warning colour, age when stale) ·
Remove. A row with `running_task` expands its `TaskLogView`. Add host: a picker of known daemon
hosts and derived hosts not on the roster.

### Delta

- **tddy-workqueue-web**: `src/HostsRosterSection.tsx`, `src/HostsRosterRow.tsx`,
  `src/AddRosterHostPicker.tsx`, `src/hostsRosterView.ts` (new); `WorkItemRow.tsx`, `WorkQueueView.tsx`
  (disk removed); `src/workItemWorktreeDisk.tsx` + spec deleted; exports.
- **tddy-session-web**: `src/useHostRoster.ts` (new), `SessionWorkQueueTab.tsx`.
- **tddy-storybook**: stories.

## Implementation Milestones

- [x] Stories + presentational components
- [x] Hook + mount
- [x] Live output
- [x] Disk cell removal

## Testing Plan

Pure `cy.mount` specs of the section (props in, callbacks out); a pane-level spec with
`mountWithRpc(withSelectedDaemon(<SessionsDrawerScreen/>), aSessionsDrawerBackend(…))` answering
`WatchHostRoster`, `StartHost`, `ExtendHostShutdown`, `ReadTaskOutput`/`WatchTask` in memory. Stories
render-checked. Cypress runs unsandboxed (memory: Electron never connects in the sandbox).

## Acceptance Tests

**tddy-workqueue-web** — `packages/tddy-workqueue-web/cypress/component/HostsRosterSectionAcceptance.cy.tsx`
- `shows a coder host's deadline with extend and cancel and calls back with the chosen extension`
- `shows start and stop only when the host advertises them`
- `shows an unreachable host with its reason`
- `marks low free disk and shows its age when stale`
- `lists only hosts not yet on the roster in the add picker`
- `calls back to remove a row and shows a running task's output inline`

**tddy-session-web** — `packages/tddy-session-web/cypress/component/SessionWorkQueueHostsRosterAcceptance.cy.tsx`
- `the work queue pane opens with the hosts roster above pending waits, automations and the work items`
- `extending a host's shutdown by one hour shows the deadline the daemon answered`
- `starting a host shows its start task's live output in the row`
- `a work item row shows no worktree disk cell`

(The planned `WorkItemRowNoDiskAcceptance.cy.tsx` is folded into the pane spec above as its last case,
`a work item row shows no worktree disk cell`, over a stats stream that has a cached size for the item.)

## Technical Debt & Production Readiness

_(populated during development)_

**Red-step baseline (2026-12-04):** the two specs run alone (`bun run cypress:component --spec …`, unsandboxed):
6 section specs and 4 pane specs failing because nothing renders or mounts yet. `tsc` is not a gate here.

**Green-step result (2026-12-06):** all 10 acceptance specs pass (`HostsRosterSectionAcceptance.cy.tsx` 6/6,
`SessionWorkQueueHostsRosterAcceptance.cy.tsx` 4/4), bun unit suites green (`tddy-workqueue-web` 183 pass /
0 fail, `tddy-session-web` 412 pass / 0 fail), `tsc --noEmit` clean for `tddy-workqueue-web` and
`tddy-storybook` (`tddy-session-web`'s cypress fixtures carry the pre-existing `$typeName` errors the
changeset already noted as not-a-gate; `src/` is clean). The section spec's hardcoded `18:30` clock was
made TZ-agnostic (derived from the deadline, the way the pane spec already does) — a test-infrastructure
fix, not an assertion change. No TODO/FIXME markers left in the touched sources.

**Deferred (user-consented, 2026-12-06):** no restructuring and no file splits in this run — the
operator's instruction for this PR. The 500-production-line gate needs no deferral: every file this PR
touched is under budget (`HostsRosterRow.tsx` 211, `WorkItemRow.tsx` 481 after the disk cell left it,
`WorkQueueView.tsx` 405 after losing the disk wiring, `useHostRoster.ts` 186, `SessionWorkQueueTab.tsx`
179, everything else ≤ 117), and the PR grew no file toward it — the disk removal took lines out of the
two largest files it touched. Any cleanup a later validation pass would express as a restructure is
recorded here as deferred instead.

## Decisions & Trade-offs

- **Extend presets (+1 h / +4 h)**, no free-time Set in the UI: the common act is "keep it up a bit
  longer"; Set stays a tool (n9).
- **Disk cell removed from work items** (operator: host free only).
- **Roster first in the pane** ("at the top of the Work Queue view").

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

### /validate-changes

Run 2026-12-06 over `origin/master..HEAD` + working tree (this run's stack gate: base is `master`
after the restack, `origin/master..HEAD` holds only this PR's two commits).

**Stack Gate**

| Check | Result |
|-------|--------|
| Stack branch | Yes — planned node n10 of `#host-roster`; base repointed to `master` after #1128 squash-merged |
| Rebase | ✅ Rebased onto `origin/master` (`63df378f3`), force-pushed with lease |
| Leak check | ✅ Clean — only this PR's commits |

**Stack Boundary**

| Check | Result |
|-------|--------|
| Changeset items implemented or deferred | ✅ All five scope items delivered |
| `## Responsibility` delivered | ✅ Complete — no `TODO(roster-web)` stub remains |
| `## Dependencies` not implemented here | ✅ Clean — proto/daemon untouched; `TaskLogView` mounted, not changed |
| `## Boundaries` respected | ✅ Clean — Hosts screen and VMs page untouched; shared `LOW_FREE_SPACE_BYTES` kept |
| No dependent's behaviour | ✅ Clean |
| Diff contains only this PR's files | ✅ Clean — `tddy-workqueue-web`, `tddy-session-web`, `tddy-storybook` only |
| No unplanned deletions | ✅ Clean — the two deleted paths (`workItemWorktreeDisk.tsx`, its spec) are changeset scope |

**Build validation**: web-only change — no Rust package affected; Rust health is CI's. Scoped web
gates: the two acceptance specs 10/10, bun units 183 + 412 pass, `tsc --noEmit` clean on
`tddy-workqueue-web` and `tddy-storybook`.

**Risk summary**: Critical 0 · Warning 0 · Info 2 — (1) the section spec's clock assertion was
TZ-brittle (hardcoded `18:30` for a UTC deadline); fixed by deriving the expected clock like the pane
spec, assertion strength unchanged; (2) `rosterRowViewOf` narrows proto bigints to numbers — safe for
the byte/ms magnitudes involved (< 2^53).

## TODO

- [x] Record initial discovery (`2026-12-04-host-roster-roster-web-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass (web-only PR: the touched Cypress specs + bun unit suites + `tsc`; Rust is CI's)
- [x] Validate changes (/validate-changes)
- [x] Refactor issues from change validation (none needed — one test-infrastructure fix: the section spec's TZ-brittle clock assertion made TZ-agnostic)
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
