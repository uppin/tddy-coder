# Changeset: opening a starting session shows its Progress tab (#start-tab 5/8)

**Date**: 2026-12-20
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — three web packages (tddy-client-web routes, tddy-session-create-web exports + fold, tddy-session-web view), a new route, cross-host clients, an auto-navigation on a live stream
**Snapshot mode:** frontend-only — JS packages only; ancestors (n1, n3) change Rust, so the brief carries the **build-local ask**. Specs use the in-memory backend.

## Initial Discovery

[2026-12-20-start-tab-progress-tab-initial-discovery.md](./2026-12-20-start-tab-progress-tab-initial-discovery.md)

## Prerequisites

| Item | Verdict | What this change does |
|---|---|---|
| `packages/tddy-session-web/docs/code-issues/oversized-file-session-main-pane.md` | ⚠ DURING | `SessionMainPane.tsx` (512) is not touched; the start view is a sibling routed by `SessionsDrawerDetailPane`. |
| `packages/tddy-session-web/docs/code-issues/oversized-file-sessions-drawer-screen.md` | ⚠ DURING | `SessionsDrawerScreen.tsx` gains only the row-click handler wiring (≤ 10 lines). |
| [`2026-08-01-session-attach-ui-follow-ups.md`](../todo/2026-08-01-session-attach-ui-follow-ups.md) | ℹ ANSWERED (for this node) | The tab reads `WatchTask` on the owning host's own client (`useTaskLog({daemonInstanceId})`), so `WatchTask` forwarding is not needed. |

## Affected Packages

- **tddy-client-web**: `src/appRoutes.ts` (+ `appRoutes.test.ts`) — start route helpers.
- **tddy-session-create-web**: `src/index.ts` exports `./startProgress`; new `src/startProgressFromLog.ts`.
- **tddy-session-web**: new `SessionStartView.tsx`, `useSessionStart.ts`; `SessionsDrawerDetailPane.tsx` (route case), `useSessionsDrawerInspector.ts` (no session selected on a start route), `SessionStartRow.tsx` (click → route).
- **tddy-workspace-web**: read-only reuse (`useTaskLog`, `TaskLogLines`).
- **tddy-storybook**: `src/tddy-session-web/SessionStartView.stories.tsx`.

## Related Feature Documentation

- [PRD-2026-12-20-start-progress-tab.md](../../ft/web/1-WIP/PRD-2026-12-20-start-progress-tab.md)
- [session-terminal-tabs.md](../../ft/web/session-terminal-tabs.md), [session-drawer.md](../../ft/web/session-drawer.md)

## Summary

`/sessions/start/<taskId>?host=<id>` renders `SessionStartView`: a tab strip (Progress, disabled
Agent), the step list folded from the start task's tagged log, the live log lines, Cancel, the
passphrase prompt, the error with Dismiss and a failure-actions slot; on success it replaces the
route with `/sessions/<sessionId>` and the session opens on its Agent tab.

## Responsibility

- `tddy-client-web`: `SESSIONS_START_SEGMENT = "start"`, `sessionsDrawerPathForStart(taskId, daemonInstanceId)`, `parseSessionsDrawerStart(location: { path: string; search?: string }): { taskId: string; host: string } | null`; `isSessionsDrawerPath` accepts the start path.
- `tddy-session-create-web`: `startProgressFromLog(lines: TaskLogLine[]): StartProgressState` and the `startProgress` exports.
- `tddy-session-web`:
  - `useSessionStart({ taskId, host })` → `{ lines, progress, state: "running"|"succeeded"|"failed"|"cancelled"|"unknown", error, sessionId, cancel(), dismiss() }` — log from `useTaskLog`, status from `TaskService.GetTask` on the host (re-read when an end line arrives), cancel via `CancelTask`, dismiss via n4's `useDismissSessionStart`;
  - `SessionStartView({ taskId, host, failureActions?: (start) => ReactNode, onReady(sessionId, host), onDismissed() })`;
  - the detail-pane route case and the row click.

## Boundaries

- Does not change how a start is made — the create flows hand off in n6/n7, filling `failureActions`.
- Does not change the session view or its tab strip; the Agent tab after hand-over is the session's own.
- Does not add `WatchTask` forwarding.

## Placement

**Streak:** `#start-tab` — n5 of 8
**Unit:** stack `task-log` — position 4 of 7 (n1 · n3 · n4 · **n5** · n6 · n7 · n8)
**Base:** `feature/start-tab/start-rows` (n4, #1277)
**Snapshot mode:** frontend-only (build-local ask)
**Why stacked:** extends n4's `SessionStartRow` and `useDismissSessionStart`; folds n1's tag vocabulary; reads n3's types.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` task-log | `TaskLogLine.tag` (generated TS) and the tag vocabulary (`start.step`, `start.clone`, `start.call`, `start.end`; attribute names) | `startProgressFromLog` reads tags by kind and attribute | define new tags or change line text |
| `n3` list-starts | `SessionStartState`, `DismissSessionStart` types | state mapping | change the proto |
| `n4` start-rows | `SessionStartRow`, `SessionStart`, `useDismissSessionStart`, `SessionManager.removeStart` | row click navigates; Dismiss reuses the hook | re-implement dismiss or row rendering |

## Draft PR contract

Route helpers (`parseSessionsDrawerStart` returning `null`), `startProgressFromLog` returning
`NO_START_PROGRESS`, `useSessionStart` returning an `unknown` state, `SessionStartView` rendering
only its tab strip — each `// TODO(progress-tab): implement` — and the failing specs below.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** yes — specs feed tagged `TaskLogLine`s through the in-memory `TaskService` (`watchTask`/`readTaskOutput`/`getTask`/`cancelTask`) and need only n1/n3's generated types and n4's components (surface).
**Concurrent with:** n3, n4, n6, n7
**Blocks:** n6, n7 (surface: route helper, `SessionStartView.failureActions`)

    n1 ⇒ n3      n1 → n5      n3 → n4 → n5 → n6 → n7      n3 ⇒ n8      (n2: standalone)

## Scope

- [ ] Route helpers + parse
- [ ] `startProgressFromLog`
- [ ] `SessionStartView` with Progress / disabled Agent tabs, lines, steps, Cancel, passphrase, error + Dismiss, failure-actions slot
- [ ] Auto-switch to the session on success (Agent tab active)
- [ ] Peer-held start read/cancelled/dismissed on its own host
- [ ] Story; docs at wrap

## Technical Changes

### State A

- `appRoutes.ts`: `/sessions`, `/sessions/new`, `/sessions/project/:id/new`, `/sessions/<id>`; `isSessionsDrawerPath` accepts one segment (:179); `parseSessionsDrawerSessionId` (:193).
- `SessionsDrawerDetailPane.tsx` (133): route cases (modal, settings, unknown session, `sessionPane`).
- `startProgress.ts` (68): `startProgressAfter(state, StartSessionEvent)`, `startProgressFailed`; not exported from `index.ts`.
- `CreateSessionStartProgress({ hostLabel, progress })`, `StartPassphrasePrompt` exported.
- `useTaskLog({ taskId, daemonInstanceId })` and `TaskLogLines` exported from `tddy-workspace-web`.

### Delta

As Responsibility. Test ids: `session-start-view`, `session-start-tab-progress`, `session-start-tab-agent` (disabled, title "Appears when the session is ready"), `session-start-cancel`, `session-start-error`, `session-start-dismiss`, `session-start-failure-actions`, `session-start-unknown`; steps reuse `create-session-start-step-<name>`; lines reuse `task-log-line-<offset>`.

## Implementation — numbered green steps

1. **Routes.** `appRoutes.ts` helpers; `isSessionsDrawerPath` accepts `/sessions/start/<id>`; `parseSessionsDrawerSessionId` returns `null` for it.
   Prove: `./dev bun test packages/tddy-client-web/src/appRoutes.test.ts`.
2. **Fold.** `startProgressFromLog.ts`: for each line with a tag, `start.step` (`boundary` begin/end, `step` name → `StartPhase_Step`, `detail`) and `start.clone` (`stage`, `percent` → `CloneProgress`) feed the existing reducer; `start.end` `failed` → `startProgressFailed`. Export `./startProgress` and `./startProgressFromLog` from `index.ts`.
   Prove: `./dev bun test packages/tddy-session-create-web/src/startProgressFromLog.test.ts`.
3. **Hook.** `useSessionStart.ts` as Responsibility (no polling: `GetTask` once on mount and once per `start.end` line or log end).
   Prove: component spec `SessionStartProgressTabAcceptance.cy.tsx` — the read/lines/steps tests.
4. **View + route.** `SessionStartView.tsx`; route case in `SessionsDrawerDetailPane.tsx` (before the unknown-session case); `useSessionsDrawerInspector.ts` selects no session there; `SessionStartRow` click → `sessionsDrawerPathForStart`.
   Prove: same spec — open/tabs tests.
5. **Cancel, passphrase, failure, dismiss.**
   Prove: same spec — cancel/failure/passphrase tests.
6. **Ready.** On `succeeded`: `navigate(sessionsDrawerPath(sessionId), { replace: true })` and select + attach on the start's host the way `handleSessionCreated` does today (reuse it via a prop, not a copy).
   Prove: same spec — ready test; and `SessionsDrawerStartRowsAcceptance.cy.tsx` (n4) still green.
7. **Story**; **scoped gates**: `./dev bun test packages/tddy-client-web/src packages/tddy-session-create-web/src packages/tddy-session-web/src`; specs `SessionStartProgressTabAcceptance.cy.tsx`, `SessionsDrawerStartRowsAcceptance.cy.tsx`, `SessionUrlStateAcceptance.cy.tsx`, `SessionsDrawerUnknownDeepLinkAcceptance.cy.tsx` (Bash unsandboxed); push; CI.
8. **Docs** at wrap: `session-terminal-tabs.md`, `session-drawer.md` (Routing).

## Testing Plan

Cypress component spec `packages/tddy-session-web/cypress/component/SessionStartProgressTabAcceptance.cy.tsx` with `mountWithRpc` + `anInMemoryRpcBackend` — two hosts (`HOST_A` selected, `HOST_B` holding the start) so every RPC is asserted against the owning host; `WatchTask` fed by a gate stream; new page object `cypress/support/pages/sessionStartPage.ts`. Unit tests with `bun test` for routes and the fold.

## Acceptance Tests

### tddy-session-web — `cypress/component/SessionStartProgressTabAcceptance.cy.tsx`
- `opens a start's view with the Progress tab active and the Agent tab disabled when its row is clicked`
- `shows each step as the start's log reports it, with the clone's percentage`
- `shows every log line of the start as it arrives, including each remote call`
- `cancels the start on the host that runs it and then shows it cancelled`
- `keeps a failed start open with its error and dismisses it back to the list`
- `switches to the session on its Agent tab once the start succeeds`
- `reads, cancels and dismisses a start held by another host on that host`
- `shows the passphrase prompt while the start waits to unlock the SSH key`
- `says the start is no longer known when its host does not hold it`

### tddy-client-web — `src/appRoutes.test.ts` (new cases)
- `builds and parses a start's path with its host`
- `does not read a start's path as a session id`

### tddy-session-create-web — `src/startProgressFromLog.test.ts`
- `folds tagged step lines into begun and finished steps`
- `carries a waiting step's detail`
- `folds clone lines into the clone's progress`
- `marks the active step failed when the log ends failed`
- `ignores untagged lines and call lines`

## TODO

- [x] Record initial discovery (`2026-12-20-start-tab-progress-tab-initial-discovery.md`)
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

- **Tab body = steps + log lines** (operator, 2026-12-20); step header from tagged lines (operator).
- **Cancel in the tab** (operator: yes).
- **A route of its own** (`/sessions/start/<taskId>?host=`) rather than an optimistic session id:
  a start has no session id until its clone ends, and the task id is what every host-side read takes.
- **Agent tab disabled, not hidden**: tells the user where the agent will appear.

## Refactoring Needed

_(populated by validation phases)_

## Validation Results

_(populated by validation commands)_
