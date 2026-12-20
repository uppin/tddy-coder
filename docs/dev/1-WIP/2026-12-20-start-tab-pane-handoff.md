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
- **tddy-workqueue-web**: `WorkQueueView.tsx` (dialog binding as a success follow-up).
- **tddy-session-web**: `SessionMainPane.tsx` / screen wiring for `/sessions/new`.

## Related Feature Documentation

- [PRD-2026-12-20-start-pane-handoff.md](../../ft/web/1-WIP/PRD-2026-12-20-start-pane-handoff.md)
- [session-drawer.md](../../ft/web/session-drawer.md) § Create Session

## Summary

`useCreateSessionSubmit` hands its stream off through n7's store on `started`; the `/sessions/new`
pane navigates to the start's Progress tab and the PR-stack `CreateSessionDialog` closes, binding its
work item in the success follow-up. The pane's inline step list, Cancel and post-`started` prompts are
removed.

## Responsibility

- `useCreateSessionSubmit({ …, onHandedOff })`: hand-off on `started` with label, project, request and `onSucceeded`.
- `CreateSessionPane` / `CreateSessionDialog` props: `onHandedOff(start)`; the dialog's `onCreated(sessionId)` runs as `onSucceeded`.
- Removal: `CreateSessionStartProgress` and the Cancel button from the pane; the branch-conflict and missing-tmux prompts raised after `started`.

## Boundaries

- Nothing before `started` changes (form, attachments, refusals).
- Does not change the store, retries, the tab or the modal (n5, n7).

## Placement

**Streak:** `#start-tab` — n8 of 8
**Unit:** stack `task-log` — position 7 of 7 (n1 · n3 · n4 · n5 · n6 · n7 · **n8**)
**Base:** `feature/start-tab/modal-handoff` (n7, #1280)
**Snapshot mode:** frontend-only (build-local ask)
**Why stacked:** uses n7's `useHandOffStart`; retries appear through n7's `HandedOffStartActions`.
(pass 2 reorder (2026-12-20, orchestrator for the operator): the modal hand-off's navigation test needs n5's start route green (n5 ⇒ modal-handoff), so the hand-off nodes moved to wave 4 and peer-starts (wave 3) moved below them, so the stack's waves don't step back. Labels: peer-starts n8→n6, modal-handoff n6→n7, pane-handoff n7→n8.)

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n7` modal-handoff | `useHandOffStart`, `HandedOffStartsProvider`, retry actions | hands off the pane's stream | change the store or retries |
| `n5` progress-tab | `sessionsDrawerPathForStart` | navigates | change the tab |
| `n4` start-rows | `addOptimisticStart` | via the screen's hand-off handler | — |

## Draft PR contract

`onHandedOff` props on `CreateSessionPane`, `CreateSessionDialog` and `useCreateSessionSubmit`
(unused, `// TODO(pane-handoff): implement`) and the failing specs below.

## Green wave

**Wave:** 4 of 4 (prediction — pass 2 settles it with the tests)
**Greenable independently:** no — its navigation test asserts n5's start route (n5 ⇒ n8). Whether a test
also exercises n7's retry buttons (which would make it n7 ⇒ n8, wave 5) is decided when its specs are written.
**Concurrent with:** n7
**Blocks:** nothing

    n1 ⇒ n3      n1 → n5      n3 → n4 ⇒ n5 ⇒ n7 → n8      n5 ⇒ n8      n3 ⇒ n6      (n2: standalone)

    stack line and waves (pass 2 reorder, 2026-12-20):
        n1 1 · n3 2 · n4 2 · n5 3 · n6 peer-starts 3 · n7 modal-handoff 4 · n8 pane-handoff 4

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

1. **Submit hook.** On `started`: `handOff({ stream, request, label, projectId, onStarted: onHandedOff, onSucceeded: onCreated })`; drop progress/cancel/prompt state.
   Prove: `cd packages/tddy-session-create-web && ../../dev bunx cypress run --component --spec cypress/component/CreateSessionHandOffAcceptance.cy.tsx` (Bash unsandboxed).
2. **Pane + dialog.** Remove the step list and Cancel; the dialog closes on `onHandedOff`.
   Prove: same spec; `CreateSessionPane.cy.tsx` updated.
3. **Work queue.** `WorkQueueView` binding runs in `onCreated` (now the success follow-up).
   Prove: `packages/tddy-session-web/cypress/component/PrStackStartSessionModalAcceptance.cy.tsx` and `PrStackAddPlannedPrStartsSessionAcceptance.cy.tsx` updated to the hand-off.
4. **`/sessions/new`.** Screen passes `onHandedOff` (the same handler as the modal's).
   Prove: `packages/tddy-session-web/cypress/component/CreateSessionHandOffScreenAcceptance.cy.tsx`.
5. **Retired specs** (ask before deleting files); **scoped gates**: `./dev bun test packages/tddy-session-create-web/src packages/tddy-workqueue-web/src packages/tddy-session-web/src`; the specs above; push; CI.
6. **Docs** at wrap.

## Testing Plan

Cypress component specs with `mountWithRpc` + `anInMemoryRpcBackend`; page objects `createSessionPage.ts`, `prStackScreenPage.ts`, `sessionStartPage.ts`.

## Acceptance Tests

### tddy-session-web — `cypress/component/CreateSessionHandOffScreenAcceptance.cy.tsx`
- `opens the start's Progress tab from the new-session pane once the start has a task`
- `shows the pane's start in the session list at once`
- `offers the branch and tmux retries for a pane start in its Progress tab`

### tddy-session-create-web — `cypress/component/CreateSessionHandOffAcceptance.cy.tsx`
- `hands the start off once it has a task and no longer shows the step list or Cancel`
- `keeps the form with the daemon's reason when the start is refused before it has a task`
- `closes the PR-stack start dialog once the start has a task`
- `binds the work item to the session once the dialog's start succeeds`

## TODO

- [x] Record initial discovery (`2026-12-20-start-tab-pane-handoff-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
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

_(populated by validation commands)_
