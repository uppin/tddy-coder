# Changeset: the new-session modal hands a start off to its Progress tab (#start-tab 6/8)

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

## Responsibility

- `tddy-session-create-web/src/handedOffStarts.tsx`:
  - `HandedOff { taskId, daemonInstanceId, request, label, projectId, outcome: "running"|"succeeded"|{branchConflict}|{missingTmux}|{failed: string} }`;
  - `HandedOffStartsProvider`, `useHandOffStart(): (args: { stream, request, label, projectId, onStarted, onSucceeded? }) => void`, `useHandedOffStart(daemonInstanceId, taskId): HandedOff | null`, `useRetryHandedOffStart()` (retry with a request override, returns the new start's hand-off).
- `useNewSessionModalStart(client, terminalClient, onHandedOff)` streaming through `client.streamStartSession`; refusals before `started` still in `error`.
- `HandedOffStartActions` in tddy-session-web: renders the retry buttons from `useHandedOffStart` (test ids `session-start-retry-existing-branch`, `session-start-retry-without-tmux`).
- Screen wiring: provider; `onHandedOff` → `addOptimisticStart` + navigate to `sessionsDrawerPathForStart`.

## Boundaries

- Does not change `/sessions/new` or the PR-stack dialog (n7).
- Does not change the Progress tab (n5) beyond filling its `failureActions` slot.
- No daemon change.

## Placement

**Streak:** `#start-tab` — n6 of 8
**Unit:** stack `task-log` — position 5 of 7 (n1 · n3 · n4 · n5 · **n6** · n7 · n8)
**Base:** `feature/start-tab/progress-tab` (n5, #1279)
**Snapshot mode:** frontend-only (build-local ask)
**Why stacked:** navigates with n5's route helper and fills n5's `failureActions`; adds rows with n4's `addOptimisticStart`.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n4` start-rows | `SessionManager.addOptimisticStart`, `SessionStart` | adds the row on `started` | change row rendering |
| `n5` progress-tab | `sessionsDrawerPathForStart`, `SessionStartView.failureActions` | navigates; renders retries in the slot | change the tab, the fold, or the route |

## Draft PR contract

`handedOffStarts.tsx` with its exports (provider passes children through, hooks return `null` /
no-op, `// TODO(modal-handoff): implement`), `useNewSessionModalStart`'s new third parameter
`onHandedOff`, `HandedOffStartActions` rendering nothing, and the failing specs below.

## Green wave

**Wave:** 3 of 3 (pass 2: was 2 — n5 moved to wave 3 on its n4 ⇒ n5 behaviour need, and this node sits above n5 in the stack, so it moves with it: a stack's waves never step back)
**Greenable independently:** yes — specs mount the drawer screen over the in-memory backend with a gated `streamStartSession`; only n4/n5 surfaces are compiled against. The ready-navigation test needs n5's view to navigate on success — it asserts only that the tab opened (n5's route), and a separate spec in n5 owns the auto-switch.
**Concurrent with:** n5 (#1279), n7, n8
**Blocks:** n7 (surface: `useHandOffStart`, `HandedOffStartActions`)

    n1 ⇒ n3      n1 → n5      n3 → n4 ⇒ n5 → n6 → n7      n3 ⇒ n8      (n2: standalone)

    stack line and waves:  n1 1 · n3 2 · n4 2 · n5 3 · n6 3 · n7 3 · n8 3

## Scope

- [ ] Modal streams and closes on `started`
- [ ] Hand-off store (drain, outcome, follow-ups)
- [ ] Shell follow-up on success
- [ ] Retry actions in the tab for branch conflict and missing tmux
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
test (n7 then deletes the pane's use of the prompt).

## Implementation — numbered green steps

1. **Store.** `handedOffStarts.tsx`: provider keeps a `Map<"<host>/<taskId>", HandedOff>`; `useHandOffStart` reads the stream until `started`, calls `onStarted({taskId, daemonInstanceId})`, then keeps reading in the provider (not the component) until the result or error and sets `outcome`; on success runs `onSucceeded(sessionId)`.
   Prove: `cd packages/tddy-session-create-web && ../../dev bunx cypress run --component --spec cypress/component/HandedOffStarts.cy.tsx` (Bash unsandboxed).
2. **Modal hook.** `useNewSessionModalStart` streams; before `started` errors go to `error` and the modal stays; on `started` hand off (Shell → `onSucceeded` opens the terminal tab; a tab failure is a toast notice, the session stays).
   Prove: `NewSessionModalHandOffAcceptance.cy.tsx` (create-web) and the existing `NewSessionModalAcceptance.cy.tsx`, `NewSessionModalShellAcceptance.cy.tsx`, `NewSessionModalPassphrasePrompt.cy.tsx` updated to the streamed RPC.
3. **Screen.** Provider in `SessionsDrawerScreen`; `onHandedOff` adds the optimistic start (label, project, host) and navigates to the start route.
   Prove: `packages/tddy-session-web/cypress/component/NewSessionModalHandOffScreenAcceptance.cy.tsx`.
4. **Retries.** `HandedOffStartActions` passed as n5's `failureActions`: "Use the existing branch" re-submits with `onBranchConflict` reuse (the same request field the pane's `BranchConflictDialog` "use existing" sets), "Start without tmux" with `runInTmux: false`; each is a new hand-off and navigates to the new start.
   Prove: same screen spec, retry tests.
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

### tddy-session-create-web — `cypress/component/HandedOffStarts.cy.tsx`
- `keeps reading a handed-off start after the component that started it unmounts`
- `records a branch conflict as the handed-off start's outcome`
- `records a missing-tmux refusal as the handed-off start's outcome`
- `runs the success follow-up with the created session id`

## TODO

- [x] Record initial discovery (`2026-12-20-start-tab-modal-handoff-initial-discovery.md`)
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

- **Retry prompts in the Progress tab** (operator, 2026-12-20), held by a screen-level store; only the
  browser that handed the start off (and still holds its request) offers them — other viewers and a
  reloaded page see the error alone.
- **The store, not the component, drains the stream**: closing the modal must not cancel the start
  (the start task runs regardless, but the stream's result is the only place the branch conflict's
  suggestion and the Shell follow-up's session id arrive for this browser).

## Refactoring Needed

_(populated by validation phases)_

## Validation Results

_(populated by validation commands)_
