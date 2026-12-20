# Changeset: the new-session modal hands a start off to its Progress tab (#start-tab 7/8)

**Date**: 2026-12-20
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — two web packages, a screen-level store that outlives the component which started the stream, retries driven from another view, a unary→stream switch
**Snapshot mode:** frontend-only — JS only; ancestors change Rust, so the brief carries the **build-local ask**.

## Initial Discovery

[2026-12-20-start-tab-modal-handoff-initial-discovery.md](./2026-12-20-start-tab-modal-handoff-initial-discovery.md)

## Prerequisites

| Item | Verdict | What this change does |
|---|---|---|
| [`2026-12-10-new-session-modal-over-500-lines.md`](../todo/2026-12-10-new-session-modal-over-500-lines.md) | ⚠ DURING | `NewSessionModal.tsx` (502) is not grown: the change lives in `useNewSessionModalStart.ts` (81) and the new store module; the modal only passes `onHandedOff`. |
| `packages/tddy-session-web/docs/code-issues/oversized-file-sessions-drawer-screen.md` | ⚠ DURING | The screen mounts the provider and passes one handler (≤ 10 lines). |

## Affected Packages

- **tddy-session-create-web**: `useNewSessionModalStart.ts`, new `handedOffStarts.tsx`, `index.ts`.
- **tddy-session-web**: `SessionsDrawerScreen.tsx` (provider), `SessionsDrawerDetailPane.tsx` (modal `onHandedOff`), new `HandedOffStartActions.tsx` (fills n5's `failureActions`).
- **tddy-storybook**: `NewSessionModal.stories.tsx` (props change).

## Related Feature Documentation

- [PRD-2026-12-20-start-modal-handoff.md](../../ft/web/1-WIP/PRD-2026-12-20-start-modal-handoff.md)
- [create-session-package.md](../../ft/web/create-session-package.md) § New session modal

## Summary

The modal streams its start; on `started` the screen's hand-off store takes the stream (and the
request, label and follow-up), the start row is added, the modal closes and the Progress tab opens.
The store drains the stream to its end, runs the Shell follow-up on success, and keeps the outcome so
the Progress tab can offer "Use the existing branch" / "Start without tmux" retries, each a new
handed-off start.

## User-visible changes

- **A taken branch name is refused, not renamed.** Today a Coding start from the new-session modal that
  names a branch already in use is silently given another branch name by the host. After this PR the
  modal asks the host to refuse it (`onBranchConflict: "reject"`); the start ends in the Progress tab
  with the conflict and the three choices the create pane's branch-conflict dialog offers (see the next
  item). A start that names no branch is unchanged. (Pass 2 finding, approved by the orchestrator for
  the operator, 2026-12-20.)
- **A taken branch offers the pane's three choices, in the Progress tab** (operator decision,
  2026-12-20 — nothing the pane offers today is lost): **Switch to the existing session** (opens the
  owner's session, starts nothing), **Add another agent on this branch** (a new start as
  `work_on_selected_branch` on the owned branch — the request pass 2 first called "Use the existing
  branch"; same test id `session-start-retry-existing-branch`) and **Use a different branch name** (a new
  start as `new_branch_from_base` under the typed name, same prompt). Both retries are new handed-off
  starts with their own Progress tab.
- The modal closes as soon as the host has accepted the start, and its Progress tab opens.
- A start refused for missing tmux offers **"Start without tmux"** in the Progress tab.

## Responsibility

- `tddy-session-create-web/src/handedOffStarts.tsx`:
  - `HandedOffOutcome` = `running` | `succeeded{sessionId}` | `branchConflict{conflict}` | `missingTmux{reason}` | `failed{reason}`;
  - `HandedOff { taskId, daemonInstanceId, request, label, projectId, outcome }`;
  - `HandOffArgs { startStream(request), request, label, projectId, onStarted(handedOff), onSucceeded?(sessionId) }`
    — pass 2: the store takes a stream *factory*, not one stream, so a retry re-opens the stream itself
    with the same `onStarted` / `onSucceeded`;
  - `HandedOffStartsProvider`; `useHandOffStart(): (args) => Promise<HandedOff>` — resolves once the start
    has its task, rejects with the host's error when refused before it; `useHandedOffStart(daemonInstanceId, taskId): HandedOff | null`;
    `useRetryHandedOffStart(): (from, override) => Promise<HandedOff>`.
- `tddy-session-create-web/src/lib/startRefusals.ts`: `isMissingTmuxRefusal` (moved from `useCreateSessionSubmit.ts`, exported).
- `useNewSessionModalStart` streams through `client.streamStartSession` via `useHandOffStart`; refusals
  before `started` still land in `error`. Green replaces `NewSessionModalProps.onStarted` with
  `onHandedOff(handedOff: HandedOff)` plus `onNotice(notice: string)` (a Shell tab that failed to open),
  and the hook's third/fourth parameters with the same two — see `## Draft PR contract`.
- A Coding start that names a branch sends `onBranchConflict: "reject"` (pass 2: the modal never sent it,
  so the daemon renamed the branch silently and no conflict could reach the tab).
- `HandedOffStartActions({ taskId, host, onOpenSession })` in tddy-session-web: renders the choices from
  `useHandedOffStart` — for a branch conflict `session-start-conflict-switch` (→ `onOpenSession(owner)`),
  `session-start-retry-existing-branch` (add-agent) and `session-start-conflict-rename-input` +
  `session-start-conflict-rename`; for missing tmux `session-start-retry-without-tmux`. The outcome
  already carries what each needs: `branchConflict.conflict` holds the branch and its `owner.sessionId`.
- Screen wiring: provider; `onHandedOff` → `addOptimisticStart` + navigate to `sessionsDrawerPathForStart`.

## Boundaries

- Does not change `/sessions/new` or the PR-stack dialog (n8).
- Does not change the Progress tab (n5) beyond filling its `failureActions` slot.
- No daemon change.

## Placement

**Streak:** `#start-tab` — n7 of 8
**Unit:** stack `task-log` — position 6 of 7 (n1 · n3 · n4 · n5 · n6 · **n7** · n8)
**Base:** `feature/start-tab/peer-starts` (n6) — cut from `feature/start-tab/progress-tab` (n5, #1279) and rebased onto n6 once n6 was cut
**Snapshot mode:** frontend-only (build-local ask)
**Why stacked:** navigates with n5's route helper and fills n5's `failureActions`; adds rows with n4's
`addOptimisticStart`. Sits above n6 only because the stack is linear (pass 2 reorder (2026-12-20, orchestrator for the operator): the modal hand-off's navigation test needs n5's start route green (n5 ⇒ modal-handoff), so the hand-off nodes moved to wave 4 and peer-starts (wave 3) moved below them, so the stack's waves don't step back. Labels: peer-starts n8→n6, modal-handoff n6→n7, pane-handoff n7→n8).

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n4` start-rows | `SessionManager.addOptimisticStart`, `SessionStart` | adds the row on `started` | change row rendering |
| `n5` progress-tab | `sessionsDrawerPathForStart`, `SessionStartView.failureActions` | navigates; renders retries in the slot | change the tab, the fold, or the route |

## Draft PR contract

`handedOffStarts.tsx` with its exports (provider passes children through, hooks return `null` /
reject, `// TODO(modal-handoff): implement`), `lib/startRefusals.ts` (`isMissingTmuxRefusal` answering
`false`), `HandedOffStartActions` rendering nothing, `startSessionOverridesFor` exported from the
package, TODO markers at the screen's modal wiring, and the failing specs below.

**Pass 2:** `NewSessionModalProps.onStarted` and `useNewSessionModalStart`'s third parameter are **not**
changed in the contract. Changing them without the streamed body would break every existing modal spec
for a reason that is not this node's red. Green changes them in step 2 together with those specs and
`NewSessionModal.stories.tsx`.

## Green wave

**Wave:** 4 of 4
**Greenable independently:** no — `closes the modal and opens the start's Progress tab …` and both retry
tests assert the start's route (`/sessions/start/:taskId?host=`), which n5's `sessionsDrawerPathForStart`
builds, and the retry tests click buttons n5's `SessionStartView` renders in its failure slot:
**behaviour need n5 ⇒ n7** (found in pass 2). `shows the handed-off start in the session list at once`
needs n4's row (n4 ⇒ n7, wave 2). The store's own spec (`HandedOffStarts.cy.tsx`) needs nothing else.
**Concurrent with:** nothing in the streak (n6 is wave 3; n8 waits on this node)
**Blocks:** n8 #1281 — **behaviour** (pass 2, n8's specs): every pane/dialog hand-off test needs this
node's store to resolve `useHandOffStart`, and n8's branch retry clicks `HandedOffStartActions`.

    n1 ⇒ n3      n1 → n5      n3 → n4 ⇒ n5 ⇒ n7 ⇒ n8      n5 ⇒ n8      n3 ⇒ n6      (n2: standalone)

    stack line and waves (pass 2):
        n1 1 · n3 2 · n4 2 · n5 3 · n6 peer-starts 3 · n7 modal-handoff 4 · n8 pane-handoff 5

## Scope

- [ ] Modal streams and closes on `started`
- [ ] Hand-off store (drain, outcome, follow-ups)
- [ ] Shell follow-up on success
- [ ] Conflict choices in the tab (switch to owner, add agent, rename) and the missing-tmux retry
- [ ] Docs at wrap

## Technical Changes

### State A

- `useNewSessionModalStart.ts` (81): unary `client.startSession(request)`; Shell follow-up via `terminalClient.startTerminalSession(tabFor(id))`; `onStarted(sessionId, notice?)`.
- Modal rendered by `SessionsDrawerDetailPane.tsx:80` with `onStarted={onSessionCreated}` → `SessionsDrawerScreen.handleNewSessionStarted` (:525).
- Branch conflict arrives as `StartSessionResponse.branchConflict` (a result, no session); missing tmux as `FAILED_PRECONDITION` naming tmux (`useCreateSessionSubmit.ts:54-60` `isMissingTmuxRefusal`).

### Delta

As Responsibility. The modal's own branch-conflict handling before hand-off disappears (a conflict is
only known at the result, after `started`), so the retry lives in the tab. Move
`isMissingTmuxRefusal` to `lib/startRefusals.ts` and export it, so the store and the pane share one
test (n8 then deletes the pane's use of the prompt).

## Implementation — numbered green steps

0. **Refusal helper.** Move `isMissingTmuxRefusal` from `useCreateSessionSubmit.ts` into `lib/startRefusals.ts`; the pane imports it.
   Prove: `./dev bun test packages/tddy-session-create-web/src/lib/startRefusals.test.ts`.
1. **Store.** `handedOffStarts.tsx`: provider keeps a `Map<"<host>/<taskId>", HandedOff>` (state, so readers re-render) plus each start's `HandOffArgs`; `useHandOffStart` calls `startStream(request)`, reads until `started`, resolves with the `HandedOff` (after calling `onStarted`), then keeps reading in the provider (not the component) until the result or error and sets `outcome` (`branchConflict` from a result carrying one; `missingTmux` from `isMissingTmuxRefusal`; else `failed` with `rawMessage`); on a session result runs `onSucceeded(sessionId)`. A stream that errors before `started` rejects; one that ends before `started` rejects naming that. `useRetryHandedOffStart` hands off `{...from.request, ...override}` with the original args.
   Prove: `cd packages/tddy-session-create-web && ../../dev bunx cypress run --component --spec cypress/component/HandedOffStarts.cy.tsx` (Bash unsandboxed).
2. **Modal hook.** `useNewSessionModalStart(client, terminalClient, onHandedOff, onNotice)` hands off through `useHandOffStart` with `startStream = client.streamStartSession`; before `started` errors go to `error` and the modal stays; on `started` `onHandedOff`. Shell → `onSucceeded` opens the terminal tab; a tab that fails calls `onNotice("The terminal tab did not open: …")`, the session stays. `buildCodingRequest` sends `onBranchConflict: "reject"` with a branch name. `NewSessionModalProps`: `onStarted` → `onHandedOff` + `onNotice`; the label is the agent's label (and the branch when named).
   Prove: `NewSessionModalHandOffAcceptance.cy.tsx` (create-web) and the existing `NewSessionModalAcceptance.cy.tsx`, `NewSessionModalShellAcceptance.cy.tsx`, `NewSessionModalPassphrasePrompt.cy.tsx` updated to the streamed RPC.
3. **Screen.** Provider in `SessionsDrawerScreen` (it also wraps `SessionsDrawerProjectComposerAcceptance.cy.tsx`'s world, which moves to `streamStartSession`); `onHandedOff` adds the optimistic start (label, project, host) and navigates to `sessionsDrawerPathForStart(taskId, host)`; `onNotice` → the screen's create notice.
   Prove: `packages/tddy-session-web/cypress/component/NewSessionModalHandOffScreenAcceptance.cy.tsx`.
4. **Conflict choices and retries.** `HandedOffStartActions` passed as n5's `failureActions` from the
   detail pane's start route, with `onOpenSession` = the screen's select-session handler. Branch
   conflict: "Switch to the existing session" → `onOpenSession(conflict.owner.sessionId)` (no start);
   "Add another agent on this branch" re-sends with `startSessionOverridesFor({ choice: "add-agent" }, conflict)`
   (`work_on_selected_branch` on the conflict's branch, `newBranchName: ""`); "Use a different branch
   name" re-sends with `startSessionOverridesFor({ choice: "rename", branchName }, conflict)`. Missing
   tmux: "Start without tmux" with `runInTmux: false`. Each retry is a new hand-off and navigates to the
   new start. Reuse `BranchConflictDialog`'s wording.
   Prove: same screen spec, the conflict and retry tests (5–8).
5. **Scoped gates.** `./dev bun test packages/tddy-session-create-web/src packages/tddy-session-web/src`; the specs above + `SessionStartProgressTabAcceptance.cy.tsx`; story builds; push; CI.
6. **Docs** at wrap.

## Testing Plan

Cypress component specs, `mountWithRpc` + `anInMemoryRpcBackend`; `streamStartSession` served by a gate stream that the test advances (`started`, phases, `result` / error). Page objects: `cypress/support/pages/` `newSessionModalPage` (create-web) and `sessionStartPage` (n5's).

## Acceptance Tests

### tddy-session-web — `cypress/component/NewSessionModalHandOffScreenAcceptance.cy.tsx`
- `closes the modal and opens the start's Progress tab once the start has a task`
- `shows the handed-off start in the session list at once`
- `keeps the modal open with the daemon's reason when the start is refused before it has a task`
- `opens a Shell start's terminal tab once its session is ready`
- `offers to use the existing branch when the start finds the branch taken, and hands off the retry`
- `offers to start without tmux when the target has none, and hands off the retry`
- `offers to switch to the session that owns a taken branch, and opens it without starting anything` (operator decision)
- `offers to start on a different branch name when the branch is taken, and hands off the retry` (operator decision)

### tddy-session-create-web — `cypress/component/HandedOffStarts.cy.tsx`
- `keeps reading a handed-off start after the component that started it unmounts`
- `resolves the hand-off with the start's task, its request and its label` (pass 2)
- `refuses the hand-off with the host's reason when the start is refused before it has a task` (pass 2)
- `records a branch conflict, with the session that owns the branch, as the handed-off start's outcome`
- `records a missing-tmux refusal as the handed-off start's outcome`
- `records any other failure after the task with its reason` (pass 2)
- `runs the success follow-up with the created session id`
- `re-sends the request with the override and holds the retry as a new start` (pass 2)

### tddy-session-create-web — `src/lib/startRefusals.test.ts` (pass 2)
- `reads a failed precondition naming tmux as the missing-tmux refusal`
- `reads no other refusal as missing tmux` (guard)

## TODO

- [x] Record initial discovery (`2026-12-20-start-tab-modal-handoff-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (orchestrator for the operator, 2026-12-20)
- [x] TDD Red — write failing unit/integration tests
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

- **Retry prompts in the Progress tab** (operator, 2026-12-20), held by a screen-level store; only the
  browser that handed the start off (and still holds its request) offers them — other viewers and a
  reloaded page see the error alone.
- **The store, not the component, drains the stream**: closing the modal must not cancel the start
  (the start task runs regardless, but the stream's result is the only place the branch conflict's
  suggestion and the Shell follow-up's session id arrive for this browser).

- **A named branch is refused, not renamed** (pass 2 finding, approved 2026-12-20): the modal never sent
  `onBranchConflict`, so the host's default renamed a taken branch and the branch-conflict retry could
  never show. Green sends `"reject"` when a Coding start names a branch; a spec pins it. User-visible —
  see `## User-visible changes`.

## Refactoring Needed

_(populated by validation phases)_

## Validation Results

**Red state (contract commit, 2026-12-20)** — PR [#1280](https://github.com/uppin/tddy-coder/pull/1280):

- `packages/tddy-session-web/cypress/component/NewSessionModalHandOffScreenAcceptance.cy.tsx` — 8/8 failing
  (the modal still makes its single unary start and stays open; no start row; no conflict choices or retry buttons).
- `packages/tddy-session-create-web/cypress/component/HandedOffStarts.cy.tsx` — 8/8 failing (store hooks
  are `TODO(modal-handoff)`: no outcome, follow-ups never called).
- `packages/tddy-session-create-web/src/lib/startRefusals.test.ts` — 1 failing, 1 guard passing.

**Harness fix (third commit, 2026-12-20):** `aSessionServiceBackend` takes a `streamStartSession`
scenario. The screen spec used a second `.implement(SessionService, …)`, which replaced every
SessionService method the backend serves and still lost `streamStartSession` to the testkit's
unary-backed stream. So the streamed start the spec scripts would never have run, even after green.
Reds after the fix (6/6) fail because the modal still makes its unary start, and the scripted stream
is never opened.
