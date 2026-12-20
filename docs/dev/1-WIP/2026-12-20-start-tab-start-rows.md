# Changeset: a starting session shows in the session list at once (#start-tab 4/8)

**Date**: 2026-12-20
**Status**: 🚧 In Progress — contract pushed (surface + failing tests)
**PR**: [#1277](https://github.com/uppin/tddy-coder/pull/1277)
**Type**: Feature
**Complexity**: 3 — one package (tddy-session-web) with component acceptance tests over an in-memory RPC backend; a new list-state branch in `SessionManager`
**Snapshot mode:** frontend-only — its own paths are all JS packages, but its ancestors (n1, n3) change Rust, so `./snapshot-mode on` refuses on this stack base: the brief carries the **build-local ask** (operator's call). Its Cypress specs use the in-memory backend and need no daemon binary, so no Rust build is needed to green it.

## Initial Discovery

[2026-12-20-start-tab-start-rows-initial-discovery.md](./2026-12-20-start-tab-start-rows-initial-discovery.md)

## Prerequisites

| Item | Verdict | What this change does |
|---|---|---|
| `packages/tddy-session-web/docs/code-issues/oversized-file-sessions-drawer-screen.md` | ⚠ DURING | `SessionsDrawerScreen.tsx` (593) gets no new logic — at most the props passing starts and the dismiss handler (≤ 10 lines). |
| [`2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md`](../todo/2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md) | — Unrelated | not changed; start rows ride the same stream |

## Affected Packages

- **tddy-session-web**: [README.md](../../../packages/tddy-session-web/README.md) — `sessionManager.ts`, `useSessionManager.ts`, `useSessionsDrawerSessionList.ts`, `SessionDrawer.tsx` / `SessionDrawerGroups.tsx` / `SessionProjectGroup.tsx`, new `SessionStartRow.tsx`, new `sessionStarts.ts`, the watcher that opens `WatchSessions` (`includeStarts: true`).
- **tddy-storybook**: `src/tddy-session-web/SessionStartRow.stories.tsx`.

## Related Feature Documentation

- [PRD-2026-12-20-start-rows.md](../../ft/web/1-WIP/PRD-2026-12-20-start-rows.md)
- [session-drawer.md](../../ft/web/session-drawer.md)

## Summary

`SessionManager` holds the listed starts beside the sessions (snapshot, `startUpsert`,
`startRemoved`, `addOptimisticStart`); the drawer renders each as a `SessionStartRow` in its project
group — running (spinner + latest line), failed/cancelled (error + ×, which dismisses it on its host),
succeeded (Ready) — until its session is listed.

## Responsibility

- `sessionStarts.ts`: `SessionStart` (view model: `taskId`, `daemonInstanceId`, `projectId`, `label`, `state`, `latestLine`, `error`, `sessionId`, `startedUnixMs`), `sessionStartOf(entry: SessionStartEntry)`, `startsAfter(starts, event)`, `startsWithoutListedSessions(starts, sessions)`.
- `SessionManager`: `starts` in its snapshot, handling of the new event arms, `addOptimisticStart(start: SessionStart)`, `removeStart(daemonInstanceId, taskId)`.
- `WatchSessions` opened with `includeStarts: true` (the `SessionWatcher` the screen wires).
- `SessionStartRow` (test ids below) and its placement in project groups and the collapsed strip.
- `useDismissSessionStart()` → `DismissSessionStart` on the owning host (`useDaemonClientFor(SessionService, daemonInstanceId)`).

## Boundaries

- Rows do not navigate (n5 adds the click and the route).
- No create-flow changes (n6, n7 call `addOptimisticStart`).
- No daemon change (n3 owns the proto and server).

## Placement

**Streak:** `#start-tab` — n4 of 8
**Unit:** stack `task-log` — position 3 of 7 (n1 · n3 · **n4** · n5 · n6 · n7 · n8)
**Base:** `feature/start-tab/list-starts` (n3, #1275)
**Snapshot mode:** see header
**Why stacked:** compiles against n3's generated `SessionStartEntry`, `SessionListEvent.startUpsert/startRemoved`, `includeStarts`, `DismissSessionStart`.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n3` list-starts | `SessionStartEntry`, `SessionStartState`, list event arms, `includeStarts`, `DismissSessionStart` in `tddy-client-web/src/gen/session_pb.ts` | maps entries to rows; opens the watch with `includeStarts`; calls dismiss | change the proto or regenerate it; implement any daemon behaviour |

## Draft PR contract

`sessionStarts.ts` exports (functions returning the empty/unchanged value, marked
`// TODO(start-rows): implement`), `SessionManager.addOptimisticStart` / `removeStart` signatures,
`SessionStartRow` rendering nothing, and the failing specs below.

## Green wave

**Wave:** 2 of 5
**Greenable independently:** yes — its specs drive the in-memory RPC backend (`mountWithRpc` + `anInMemoryRpcBackend`) with hand-built `SessionStartEntry` events; it needs only n3's generated types (surface).
**Concurrent with:** n3 `list-starts` (#1275)
**Blocks:** n5 #1279 (behaviour: its row-click test clicks this node's row), n7 #1280 and n8 #1281 (behaviour: their screen tests assert the row `addOptimisticStart` adds)

    n1 ⇒ n3      n1 → n5      n3 → n4 ⇒ n5 ⇒ n7 ⇒ n8      n4 ⇒ n7, n8      n5 ⇒ n8      n3 ⇒ n6      (n2: standalone)

    stack line and waves (pass 2, final): n1 1 · n3 2 · n4 2 · n5 3 · n6 peer-starts 3 · n7 modal-handoff 4 · n8 pane-handoff 5

## Scope

- [ ] Starts in the manager's state (snapshot, upsert, removed, optimistic)
- [ ] Start rows in project groups and the collapsed strip
- [ ] × dismisses on the owning host
- [ ] Storybook story for the row's three states
- [ ] Docs at wrap (`session-drawer.md`)

## Technical Changes

### State A

- `sessionManager.ts` (419): sessions only; `addOptimisticSession(entry)` at :313; watcher events (`snapshot`, `upsert`, `removed`, `unreachable`).
- `SessionDrawer.tsx` (449), `SessionDrawerGroups.tsx` (221), `SessionProjectGroup.tsx` (46): session rows per project; collapsed strip of dots.
- The watch is opened without `includeStarts` (field does not exist before n3).

### State B / Delta

As Responsibility. Test ids: `sessions-start-row-<taskId>`, `sessions-start-spinner-<taskId>`,
`sessions-start-latest-<taskId>`, `sessions-start-error-<taskId>`, `sessions-start-dismiss-<taskId>`,
`sessions-start-ready-<taskId>`, `sessions-start-dot-<taskId>` (collapsed strip). The row carries its phase in `data-state`
(`running` / `succeeded` / `failed` / `cancelled`); a cancelled row says "Cancelled", has no error
element, and offers the same ×.

## Implementation — numbered green steps

Run from the repo root; install deps with `./dev bun run local-registry-install` (never plain `bun install`).

1. **View model.** Write `packages/tddy-session-web/src/sessionStarts.ts` and its unit tests.
   Prove: `./dev bun test packages/tddy-session-web/src/sessionStarts.test.ts`.
2. **Manager.** In `sessionManager.ts`: `starts: SessionStart[]` in the snapshot the hook reads; fold `snapshot.starts`, `startUpsert`, `startRemoved`; `addOptimisticStart`, `removeStart`; drop a start once a session with its `sessionId` is listed. Open the watch with `includeStarts: true` where the screen's `SessionWatcher` builds its `WatchSessionsRequest`.
   Prove: `./dev bun test packages/tddy-session-web/src/sessionManager.test.ts`.
3. **Rows.** `SessionStartRow.tsx`; render starts in `SessionProjectGroup` above sessions (unknown project → the "Other" group); dots in the collapsed strip.
   Prove: `cd packages/tddy-session-web && ../../dev bunx cypress run --component --spec cypress/component/SessionsDrawerStartRowsAcceptance.cy.tsx` (Bash unsandboxed — Electron does not connect in the sandbox).
4. **Dismiss.** `useDismissSessionStart`; × calls it on the start's host; on success `removeStart`; on refusal the row shows the reason in `sessions-start-error-<taskId>`.
   Prove: the same spec (dismiss tests).
5. **Story** `packages/tddy-storybook/src/tddy-session-web/SessionStartRow.stories.tsx` (running, failed, cancelled, ready).
6. **Scoped gates.** `./dev bun test packages/tddy-session-web/src`; the spec above plus `SessionDrawer.cy.tsx`, `SessionsDrawerProjectGroupsAcceptance.cy.tsx`, `SessionsDrawerCrossHostAcceptance.cy.tsx` (regressions); push; CI.
7. **Docs** at wrap: `docs/ft/web/session-drawer.md` (start rows).

## Testing Plan

Cypress component tests with `mountWithRpc` + `anInMemoryRpcBackend`; the `WatchSessions` stream
fed by the spec's own `aHost()` world — a `watchSessions` generator the spec pushes events into
(the `SessionsDrawerManualRefresh.cy.tsx` pattern, registered with `onUnary` too) plus a recording
`dismissSessionStart`; page object `cypress/support/pages/sessionStartRowsPage.ts` (pass 2: its own
file rather than more lines in the 700-line `sessionsDrawerPage.ts`). Two hosts via the existing cross-host fixtures for the remote dismiss.

## Acceptance Tests

### tddy-session-web — `cypress/component/SessionsDrawerStartRowsAcceptance.cy.tsx`
- `shows a running start in its project group with a spinner and its latest line`
- `updates the start's latest line as the daemon sends upserts`
- `replaces the start row with the session row once the session is listed`
- `shows a failed start's error and a dismiss control`
- `shows a cancelled start as cancelled, without an error, and offers the same dismiss` (added at the 6e review: matches n3's cancelled-stays-until-dismissed rule)
- `dismisses a failed start on the host that ran it and removes the row`
- `shows the daemon's reason on the row when a dismiss is refused`
- `asks the daemon for starts when it opens the session list watch`
- `removes the start row when the daemon says the start was removed` (pass 2: another viewer's dismiss)

### tddy-session-web — `src/sessionStarts.test.ts`
- `labels a start by its display name, else its agent and session type`
- `reads a running entry into the row's view of it`
- `reads a failed entry's error and a succeeded entry's session`
- `upserts a start by its host and task id`
- `adds a start it has not seen, and drops a removed one`
- `replaces the starts with a snapshot's`
- `drops a start whose session is listed`

### tddy-session-web — `src/sessionManager.test.ts` (new `describe`)
- `lists the snapshot's starts and applies the start upserts and removals that follow it`
- `drops a succeeded start once its session is listed`
- `shows an optimistically added start at once and does not duplicate it when listed` — moved here
  from the Cypress spec in pass 2: no n4 UI calls `addOptimisticStart` (n6 and n7 do), so the
  component spec could reach it only through a test-only hook
- `removes a dismissed start and tells its subscribers`

## TODO

- [x] Record initial discovery (`2026-12-20-start-tab-start-rows-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (orchestrator, for the operator, 2026-12-20; added the cancelled-row red)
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

### Contract commit notes (2026-12-20)

- **Surface (all `TODO(start-rows)`):** `src/sessionStarts.ts` (`SessionStart`, `SessionStartPhase`,
  `sessionStartOf`, `startsAfter`, `startsWithoutListedSessions`); `SessionManager.starts`,
  `addOptimisticStart`, `removeStart`; `useSessionManager` returns `starts`, `addOptimisticStart`,
  `removeStart` (pass-throughs; the watch request still lacks `includeStarts`);
  `src/SessionStartRow.tsx` (renders nothing); `src/useDismissSessionStart.ts`
  (`useDismissSessionStart(sessionToken) → (start) => Promise<DismissOutcome>`). The drawer does not
  render starts yet — wiring `starts` through `SessionsDrawerScreen` → `SessionDrawer` → groups is
  green step 3.
- **Baseline:** the base (n3, #1275) changes no TS outside the regenerated `session_pb.ts`; the
  existing `sessionManager.test.ts` (20) passes on it.
- **Red state** — 🔴 all intended, each on this node's own TODO:
  - `SessionsDrawerStartRowsAcceptance.cy.tsx` — 🔴 9/9 (watch asked without `includeStarts`; no
    start row renders). The project group the row belongs in renders, so the spec's world is sound.
  - `sessionStarts.test.ts` — 🔴 7/7; `sessionManager.test.ts` — 🔴 4 new, 20 existing pass.
- **No Rust:** the node needs no cargo run; n3's generated types are its only dependency (surface).

## Decisions & Trade-offs

- **Row = spinner + latest line** (operator, 2026-12-20).
- **Failed rows stay until dismissed; × deletes for every viewer** (operator).
- **Start rows above sessions, never folded under "More"**: a start is the newest thing in a group.

## Refactoring Needed

_(populated by validation phases)_

## Validation Results

_(populated by validation commands)_
