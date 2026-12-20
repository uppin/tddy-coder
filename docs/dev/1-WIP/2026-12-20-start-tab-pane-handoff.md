# Changeset: the create pane and the PR-stack dialog hand a start off too (#start-tab 8/8)

**Date**: 2026-12-20
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 3 — web packages (session-create-web, workqueue-web, session-web wiring), mostly removal of the pane's in-form progress; one cross-package follow-up (work-item binding)
**Snapshot mode:** frontend-only — JS only; ancestors change Rust, so the brief carries the **build-local ask**.

## Initial Discovery

[2026-12-20-start-tab-pane-handoff-initial-discovery.md](./2026-12-20-start-tab-pane-handoff-initial-discovery.md)

## Prerequisites

| Item | Verdict | What this change does |
|---|---|---|
| `packages/tddy-session-create-web/docs/code-issues/oversized-file-use-create-session-pane-state.md` | ⚠ DURING | `useCreateSessionPaneState.tsx` (506) loses the in-form progress/cancel/prompt state; it must end smaller. Not split here. |
| `packages/tddy-session-web/docs/code-issues/oversized-file-session-main-pane.md` | ⚠ DURING | `SessionMainPane.tsx` (512) gets at most the `onHandedOff` pass-through. |

## Affected Packages

- **tddy-session-create-web**: `useCreateSessionSubmit.ts`, `CreateSessionPane.tsx`, `useCreateSessionPaneState.tsx`, `CreateSessionDialog.tsx`, `createSessionPaneProps.ts`.
- **tddy-workqueue-web**: `WorkQueueView.tsx` (dialog closes on hand-off; binding as a success follow-up).
- **tddy-session-web**: `SessionMainPane.tsx`, `sessionMainPaneProps.ts`, `SessionWorkQueueTab.tsx`, screen wiring for `/sessions/new` and the Work queue tab.
- **tddy-web**: 4 specs that mount `CreateSessionPane` (provider wrap at green).

## Related Feature Documentation

- [PRD-2026-12-20-start-pane-handoff.md](../../ft/web/1-WIP/PRD-2026-12-20-start-pane-handoff.md)
- [session-drawer.md](../../ft/web/session-drawer.md) § Create Session

## Summary

`useCreateSessionSubmit` hands its stream off through n7's store on `started`; the `/sessions/new`
pane navigates to the start's Progress tab and the PR-stack `CreateSessionDialog` closes, binding its
work item in the success follow-up. The pane's inline step list, Cancel and post-`started` prompts are
removed.

## User-visible changes

- Starting from `/sessions/new` leaves the form for the start's Progress tab as soon as the host has
  accepted the start; the PR-stack "Start session" dialog closes at the same moment. The start's steps,
  its Cancel and its log are in the tab, not in the form.
- **A taken branch's choices move to the tab, all three kept** (operator decision, 2026-12-20). The
  pane's branch-conflict dialog is replaced by the same three choices in the start's Progress tab (n7):
  **Switch to the existing session**, **Add another agent on this branch** and **Use a different branch
  name**. Nothing the pane offers today is lost.
- A start refused for missing tmux after it had its task offers **"Start without tmux"** in the tab, not
  in the form.
- Per-attachment *materializing* progress (reported on the stream after `started`) leaves the form and
  **must be rendered in the Progress tab's log/steps** (operator decision, 2026-12-20); upload progress
  before `started` is unchanged. The tab reads the start task's log, and that log does not carry
  materializing today: n1's tags are `start.step`, `start.clone`, `start.call`, `start.worktree` and
  `start.end`. Only the start stream's `attachmentProgress` events do, which reach only the handing
  browser. No test pins it in this contract. Green chooses between a `start.attachment` log tag on the host
  (every viewer sees it) and keeping the events on n7's `HandedOff` (the handing browser only), and
  asks before taking the host route, which reopens n1. Recorded in
  [2026-12-20-start-tab-attachment-progress-in-tab.md](../todo/2026-12-20-start-tab-attachment-progress-in-tab.md).

## Responsibility

- `useCreateSessionSubmit({ …, onHandedOff })`: hand-off on `started` with label, project, request and `onSucceeded`.
- `CreateSessionPane` / `CreateSessionDialog` props: `onHandedOff(start)`; the dialog's `onCreated(sessionId)` runs as `onSucceeded`.
- `WorkQueueView.onChildStartHandedOff(start)` (tddy-workqueue-web): the dialog closes on hand-off; the view
  keeps the node so `onChildSessionStarted` (the work-item binding) still fires on success.
- `SessionWorkQueueTab.onChildStartHandedOff` and `SessionMainPane.onStartHandedOff` (tddy-session-web):
  pass-throughs; the screen passes the modal's hand-off handler (add the row, open the Progress tab).
- Removal: `CreateSessionStartProgress` and the Cancel button from the pane; the branch-conflict and missing-tmux prompts raised after `started`.

## Boundaries

- Nothing before `started` changes (form, attachments, refusals).
- Does not change the store, retries, the tab or the modal (n5, n7).

## Placement

**Streak:** `#start-tab` — n8 of 8
**Unit:** stack `task-log` — position 7 of 7 (n1 · n3 · n4 · n5 · n6 · n7 · **n8**)
**Base:** `feature/start-tab/modal-handoff` (n7, #1280) — PR [#1281](https://github.com/uppin/tddy-coder/pull/1281)
**Snapshot mode:** frontend-only (build-local ask)
**Why stacked:** uses n7's `useHandOffStart`; retries appear through n7's `HandedOffStartActions`.
(pass 2 reorder (2026-12-20, orchestrator for the operator): the modal hand-off's navigation test needs n5's start route green (n5 ⇒ modal-handoff), so the hand-off nodes moved to wave 4 and peer-starts (wave 3) moved below them, so the stack's waves don't step back. Labels: peer-starts n8→n6, modal-handoff n6→n7, pane-handoff n7→n8.)

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n7` modal-handoff | `useHandOffStart`, `HandedOffStartsProvider`, `HandedOff`, retry actions, the screen's hand-off handler | hands off the pane's and the dialog's stream; the screen passes n7's handler down | change the store, its outcome type, or the retries |
| `n5` progress-tab | `sessionsDrawerPathForStart` | navigates | change the tab |
| `n4` start-rows | `addOptimisticStart` | via the screen's hand-off handler | — |

## Draft PR contract

`onHandedOff` props on `CreateSessionPane`, `CreateSessionDialog` and `useCreateSessionSubmit`;
`WorkQueueView.onChildStartHandedOff`, `SessionWorkQueueTab.onChildStartHandedOff`,
`SessionMainPane.onStartHandedOff` (all unused, `// TODO(pane-handoff): implement`); a TODO at the
screen's `SessionMainPane` wiring; `createSessionPage.startCancelButton` (create-web page object); and
the failing specs below.

**Pass 2:** the props are **optional** in the contract so the ~30 specs that mount `CreateSessionPane`
keep compiling. Green makes `onHandedOff` required on the pane and the dialog (a pane that hands off with
nobody to open the tab is a bug, not a mode) and mounts those specs under `HandedOffStartsProvider` — see
green step 2.

## Green wave

**Wave:** 5 of 5 (pass 2: was predicted 4)
**Greenable independently:** no — **behaviour need n7 ⇒ n8** (found in pass 2): every hand-off test needs
n7's store to resolve `useHandOffStart` once the start has its task (today it rejects with
`TODO(modal-handoff)`), and the screen's branch retry clicks n7's `HandedOffStartActions`. The screen
tests also assert n5's start route and tab (n5 ⇒ n8) and n4's row (n4 ⇒ n8).
**Concurrent with:** nothing — green after n7 (#1280) is green
**Blocks:** nothing

    n1 ⇒ n3      n1 → n5      n3 → n4 ⇒ n5 ⇒ n7 ⇒ n8      n5 ⇒ n8      n3 ⇒ n6      (n2: standalone)

    stack line and waves (pass 2):
        n1 1 · n3 2 · n4 2 · n5 3 · n6 peer-starts 3 · n7 modal-handoff 4 · n8 pane-handoff 5

## Scope

- [ ] `/sessions/new` hands off and navigates
- [ ] PR-stack dialog hands off, closes, binds on success
- [ ] In-pane progress/cancel/post-start prompts retired; specs that covered them moved or deleted (ask before deleting a spec file)
- [ ] Docs at wrap (`session-drawer.md` § Start progress / Cancel)

## Technical Changes

### State A

- `useCreateSessionSubmit.ts` (259): streams, folds `startProgressAfter`, shows `branchConflict` / `missingTmux` prompts, `cancelStart` via `TaskService.cancelTask`, calls `onCreated` with the session id at the result.
- `CreateSessionPane.tsx` (387) renders `CreateSessionStartProgress` and Cancel; `CreateSessionDialog.tsx` (106) closes on `onCreated`; `WorkQueueView.tsx` binds the item in `onCreated`.

### Delta

As Responsibility. Specs `CreateSessionStartProgress.cy.tsx`, `CreateSessionStartCancel.cy.tsx`, `SessionStartAndIndexingProgress.cy.tsx`, `CreateSessionBranchConflictAcceptance.cy.tsx`, `CreateSessionMissingTmuxPrompt.cy.tsx`, `CreateSessionMissingTmuxAcceptance.cy.tsx` cover retired behaviour: each test is moved to the tab specs where n5/n7 already cover it, or deleted **after asking**. A branch conflict known **before** `started` does not exist (it is a result), so the pane's `BranchConflictDialog` use goes.

## Implementation — numbered green steps

0. **Rebase first.** `/pr-stack-rebase` onto `feature/start-tab/modal-handoff`; n7 must be green (its
   `HandedOffStarts.cy.tsx` passes) before step 1 can go green.
1. **Submit hook** (`src/useCreateSessionSubmit.ts`). After `stageAttachments()` and the request is built:
   `handOff({ startStream: (r) => client.streamStartSession(r), request: sent, label, projectId, onStarted: onHandedOff, onSucceeded: onCreated })`
   from `useHandOffStart()`; a rejection (refused before `started`) lands in `error` as today. Drop
   `branchConflict`, `missingTmux`, `startTask`, `startCancel`, `resolveBranchConflict`, `startWithoutTmux`
   and `cancelMissingTmux`; `isMissingTmuxRefusal` now lives in `lib/startRefusals.ts` (n7). The label is
   the agent's label. `startSessionStreamed` in `useSessionAttachments.ts` loses its post-`started` use;
   keep staging there.
   Prove: `cd packages/tddy-session-create-web && ../../dev bunx cypress run --component --spec cypress/component/CreateSessionHandOffAcceptance.cy.tsx` (Bash unsandboxed) — 4/4.
2. **Pane + dialog** (`CreateSessionPane.tsx`, `useCreateSessionPaneState.tsx`, `CreateSessionDialog.tsx`,
   `createSessionPaneProps.ts`). Remove `CreateSessionStartProgress`, Cancel and the `BranchConflictDialog`
   / missing-tmux prompt from the pane; `onHandedOff` becomes **required**; the dialog passes its
   `onHandedOff` through. Mount every spec that mounts the pane or the dialog under
   `HandedOffStartsProvider` (create-web: ~25 specs; tddy-web: 4) — a `mountTheForm` helper in each
   package's `cypress/support` is the cheap way. `useCreateSessionPaneState.tsx` must end **smaller** than
   506 lines (code-issue record).
   Prove: the specs above plus `CreateSessionPane.cy.tsx`, `CreateSessionAttachmentProgress.cy.tsx`.
3. **Work queue** (`tddy-workqueue-web/src/WorkQueueView.tsx`). The dialog's `onHandedOff` closes it
   (`setStartSessionNode(null)`) and calls `onChildStartHandedOff`; the node is kept (closure or ref) so
   `onCreated` → `onChildSessionStarted` still binds the item on success.
   Prove: `cd packages/tddy-workqueue-web && ../../dev bunx cypress run --component --spec cypress/component/WorkQueueStartSessionHandOffAcceptance.cy.tsx` — 2/2; then
   `PlannedPrListStartSessionDirectMountAcceptance.cy.tsx`, and in session-web
   `PrStackStartSessionModalAcceptance.cy.tsx` / `PrStackAddPlannedPrStartsSessionAcceptance.cy.tsx`
   moved to a streamed start (they stub the unary `startSession`, which the form no longer calls).
4. **`/sessions/new` and the Work queue tab** (`SessionMainPane.tsx`, `SessionWorkQueueTab.tsx`,
   `SessionsDrawerScreen.tsx`). The screen passes n7's hand-off handler as `onStartHandedOff`; the main pane
   gives it to the pane's `onHandedOff` and the tab's `onChildStartHandedOff`. `SessionMainPane.tsx` (512)
   takes the pass-through only.
   Prove: `cd packages/tddy-session-web && ../../dev bunx cypress run --component --spec cypress/component/CreateSessionHandOffScreenAcceptance.cy.tsx` — 4/4.
5. **Retired specs** (ask before deleting files); **scoped gates**: `./dev bun test packages/tddy-session-create-web/src packages/tddy-workqueue-web/src packages/tddy-session-web/src`; the specs above; push; CI.
6. **Docs** at wrap.

## Testing Plan

Cypress component specs with `mountWithRpc` + `anInMemoryRpcBackend`; page objects `createSessionPage.ts`, `prStackScreenPage.ts`, `sessionStartPage.ts`.

## Acceptance Tests

### tddy-session-web — `cypress/component/CreateSessionHandOffScreenAcceptance.cy.tsx`
- `opens the start's Progress tab from the new-session pane once the start has a task`
- `shows the pane's start in the session list at once`
- `offers the branch-conflict choices in the Progress tab when a pane start finds its branch taken, and hands off the add-agent retry`
  (asserts switch, add-agent and rename are offered; the switch, rename and tmux paths are n7's own
  tests, reached by the pane through the same store)
- `closes the dialog and opens the start's Progress tab once the start has a task` (PR-stack stack view)

### tddy-session-create-web — `cypress/component/CreateSessionHandOffAcceptance.cy.tsx`
- `hands the start off once it has a task and no longer shows the step list or Cancel`
- `keeps the form with the daemon's reason when the start is refused before it has a task` (guard: passes today and must keep passing)
- `passes the session id to onCreated once the handed-off start succeeds`
- `hands the dialog's start off once it has a task, so its caller can close it`

### tddy-workqueue-web — `cypress/component/WorkQueueStartSessionHandOffAcceptance.cy.tsx`
- `closes the PR-stack start dialog once the start has a task`
- `binds the work item to the session once the dialog's start succeeds`

## TODO

- [x] Record initial discovery (`2026-12-20-start-tab-pane-handoff-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (orchestrator for the operator, 2026-12-20; conflict choices kept — see User-visible changes)
- [x] TDD Red — write failing unit/integration tests (no unit-level surface beyond the props; the specs drive it)
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests — verify 100% pass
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
- [ ] Linting and formatting
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap

## Technical Debt & Production Readiness

_(populated during development)_

## Decisions & Trade-offs

- **All three entry points hand off** (operator, 2026-12-20).
- **The dialog's work-item binding waits for success**: the session id exists only then.

## Refactoring Needed

_(populated by validation phases)_

## Validation Results

**Red state (contract commit, 2026-12-20)** — PR [#1281](https://github.com/uppin/tddy-coder/pull/1281):

- `packages/tddy-session-web/cypress/component/CreateSessionHandOffScreenAcceptance.cy.tsx` — 4/4 failing
  (the pane keeps the stream and stays on `/sessions/new`; no start row; no conflict choices; the PR-stack dialog stays open).
- `packages/tddy-session-create-web/cypress/component/CreateSessionHandOffAcceptance.cy.tsx` — 3 failing
  (`onHandedOff` never called), 1 guard passing (a refusal before `started` keeps the form).
- `packages/tddy-workqueue-web/cypress/component/WorkQueueStartSessionHandOffAcceptance.cy.tsx` — 2/2
  failing (the dialog stays open in its submitting state).

Each failure is this node's missing hand-off; all also need n7 green before they can pass (n7 ⇒ n8).
