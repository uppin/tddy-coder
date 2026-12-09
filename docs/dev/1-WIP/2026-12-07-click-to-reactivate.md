# Changeset: clicking a was-live or disconnected session reactivates it with progress

**Date**: 2026-12-07
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — one package, but ordering semantics: one reactivation per selection, cancelled on reselection, and racing the listing refresh. It also touches the oversized `SessionsDrawerScreen.tsx`.
**Base**: `feature/live-truth/drawer-liveness` (n4, #1183)
**PR**: [#1184](https://github.com/uppin/tddy-coder/pull/1184)

## Initial Discovery

[2026-12-07-click-to-reactivate-initial-discovery.md](./2026-12-07-click-to-reactivate-initial-discovery.md)

## Prerequisites

| Record | Verdict |
|---|---|
| `packages/tddy-session-web/docs/code-issues/oversized-file-sessions-drawer-screen.md` (572, unclaimed) | **During.** The reactivation is wired through the screen. The wiring lands in `useSessionsDrawerActivation.ts` and a new `useSessionReactivation.ts`, so the screen grows by no more than a prop. If it grows at all, `/pr-wrap` 3.5 splits it here. |

## Affected Packages

- `tddy-session-web`:
  - `useSessionsDrawerActivation.ts`, plus a new `useSessionReactivation.ts`;
  - `useSessionsDrawerPaneActions.ts`;
  - `DormantAgentTerminal.tsx` (state-dependent message and action);
  - `ProjectHomeEntry.tsx` and `useEnsureProjectHome.ts` (select first, then stream the ensure).

## Related Feature Documentation

- [PRD-2026-12-07-click-to-reactivate.md](../../ft/web/1-WIP/PRD-2026-12-07-click-to-reactivate.md)

## Summary

| You select… | What happens |
|---|---|
| A `WAS_LIVE` session | The pane switches, and one streamed resume (`RESUME_MODE_RESUME`) starts. The toast shows its progress. |
| An `UNREACHABLE` session | One streamed re-attach-only starts. The toast reads "Reconnecting…" and shows the reason and Retry on failure. |
| The project main entry | The pane switches first, then the ensure streams. |
| A `STOPPED` session | Nothing starts. |

## Responsibility

- `useSessionReactivation(selectedSession)` owns:
  - the one-reactivation-per-selection rule;
  - the mode choice (`WAS_LIVE` → resume, `UNREACHABLE` → re-attach only);
  - cancelling on reselection;
  - handing the progress and the error to the toast.
- `DormantAgentTerminal` takes a `reactivation` prop (message, progress, error, retry) next to `onResume`.
- `useEnsureProjectHome`, on a recorded main: select it, then stream the ensure, feeding the same toast.

## Boundaries

This node does **not**:
- change the daemon, the proto, the indicators (n4), or the progress list (n2);
- reactivate a `STOPPED` session by itself;
- change the retry cycle's backoff.

## Placement

**Streak:** `#live-truth`, n5 of 5.
**Unit:** stack `agent-run-record`, position 5 of 5 (n1 · n2 · n3 · n4 · **n5**).
**Base:** `feature/live-truth/drawer-liveness` (n4).
**Why stacked:** it consumes n2's streamed resume and progress toast, and n4's liveness-aware connection status.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n2 resume-progress (#1181) | `streamResume(sessionId, mode, onEvent)`, `ResumeProgress`, `Toast.progress`, `StreamEnsureProjectHomeSession` | calls `streamResume` / the streamed ensure and renders `ResumeProgress` in the toast | change the reducer, the list or the RPCs |
| n3 liveness-states (#1182) | `SessionEntry.liveness` | picks the mode | — |
| n4 drawer-liveness (#1183) | `livenessOf`, `connectionStatusForSession` states | decides whether a selection reactivates | change the indicators or grouping |

## Draft PR contract

The first push is `useSessionReactivation` and `DormantAgentTerminal`'s `reactivation` prop, declared with `// TODO(click-to-reactivate): implement` bodies, plus the failing tests below.

## Green wave

**Wave:** 3 of 3.
**Greenable independently:** after n2 and n4 are green. Its tests exercise n2's streamed resume through the in-memory backend's streamed fixture, and n2's progress list rendering.
**Concurrent with:** none.
**Blocks:** none.

## Scope

- [x] Selecting a was-live session streams one resume, with progress.
- [x] Selecting an unreachable session streams one re-attach-only, with "Reconnecting…", the reason and Retry.
- [x] A stopped session starts nothing.
- [x] Reselection cancels.
- [x] The project main entry selects first, then streams the ensure.

## Technical Changes

### State A

- `useSessionsDrawerActivation.ts:92-182` connects only `if (session.isActive)`, and never resumes.
- The home entry ensures first and selects afterwards (`useEnsureProjectHome.ts:40-71`). Its `pending` state is never drawn (`ProjectHomeEntry.tsx:32-44`).

### State B

As in the Summary. The toast is the single surface showing reactivation progress.

### Delta

Per the Responsibility section.

## Implementation Milestones

- [x] Reactivation starts exactly once per selection of a was-live or unreachable session.
- [x] Mode by liveness.
- [x] Cancel on reselection.
- [x] Toast shows message, progress, error, Retry.
- [x] Home entry: select, then stream.

## Testing Plan

Cypress component tests with `mountWithRpc` + `anInMemoryRpcBackend`:
- streamed resume and ensure fixtures;
- a counter of streamed calls, to prove "exactly once";
- a held stream, to prove cancellation.

## Acceptance Tests

| Test | File |
|---|---|
| `selecting a was-live session shows its pane and streams one resume with progress in the toast` | `packages/tddy-session-web/cypress/component/SessionReactivateOnSelectAcceptance.cy.tsx` |
| `selecting an unreachable session streams one reattach-only and reads Reconnecting` | same |
| `a failed reconnect names the reason and offers Retry` | same |
| `selecting a stopped session starts nothing and offers Resume` | same |
| `selecting another session cancels a running reactivation` | same |
| `shows main's pane before the ensure answers, with the ensure's progress in the toast` | same file (`SessionReactivateOnSelectAcceptance.cy.tsx`, its own `describe`) |

## Technical Debt & Production Readiness

- **Acceptance-test review:** the operator waived it for nodes 3–5 (2026-12-08).
- **Surface published in the contract:**
  - `useSessionReactivation(selected, reactivate)` returns `{ reactivation, retry }`, with the `ReactivationState` and `Reactivate` types (an `AbortSignal` cancels).
  - `DormantAgentTerminal` gains `reactivation` and `onRetryReactivation`.
  - The in-memory backend's `streamEnsureProjectHomeSession` scenario is `Unimplemented` when absent.
- **For green:** once the main entry streams its ensure, the existing home specs that stub only the unary `EnsureProjectHomeSession` (`ProjectHomeReplaceAcceptance`, `ProjectHomeSetupPaneAcceptance`, `SessionsDrawerProjectSettingsAcceptance`, `SessionsDrawerProjectHomeAcceptance`) need a streamed fixture. A `setup`/replace (with `start`) may stay unary, which is green's call to record.

### Green's calls, recorded

- **A plain ensure streams; a `start` spec stays unary.** `useEnsureProjectHome.ensure` now runs
  `StreamEnsureProjectHomeSession` (its events are the reactivation toast's progress); `start`
  (the setup pane and **Replace main**, which carry a start spec) keeps the unary
  `EnsureProjectHomeSession`. Of the four specs above only
  `SessionsDrawerProjectHomeAcceptance` exercised the plain ensure — it now mounts the screen with
  a streamed fixture; the other three never leave the `start` path and are untouched.
- **The main entry's click is begun before its selection lands.** `ProjectHomeEntry` passes its
  `homeSessionId` through `onEnsureProjectHome`; the screen selects it and starts the ensure in the
  same click, and the selection effect skips a session already reactivating — so the ensure is
  that selection's one reactivation, and no resume runs beside it. The ensure reads "Ensuring…"
  for its message in the same toast; its failure keeps the unary flow's `NOT_FOUND` → setup-pane
  routing. The entry's own pending and error displays are gone — the toast is the single surface
  showing reactivation progress, as the changeset's State B says.
- **Retry is the toast's manual Retry, not the resume retry cycle.** The cycle (`#target-key` 3/3)
  still owns the explicit Resume; a reactivation re-runs only when its Retry is pressed, and the
  passphrase prompt and attach claim are shared with `resume` unchanged.
- **Test adjustments (selectors and fixtures only; no assertion changed):**
  - `SessionReactivateOnSelectAcceptance` found the was-live and unreachable rows with
    `selectEndedSession`, whose fold lookup assumes a row under the **More** fold. Since n4 landed,
    was-live and unreachable rows sit with the **Active** group, so the lookup never found them and
    four tests failed before reaching their own assertions. They now click the row where it stands
    (`drawerItem(id).click()`); the stopped session's selection still goes through
    `selectEndedSession`. Every assertion is exactly as the contract committed it. (Recorded at the
    orchestrator's direction.)
  - The cancel test's held stream now waits on the handler context's `signal` (the third argument
    `aSessionServiceBackend`'s `streamResumeSession` scenario now passes through), because the
    in-memory transport cancels a stream only when its handler observes the abort — the convention
    the repo's other held-stream specs already follow. The assertion is unchanged: the stream was
    let go when another session was selected.
- **Typecheck:** `tddy-session-web` is excluded from the Web lint gate (known pre-existing errors);
  against the base branch the package's error count went 190 → 188, none added.

## Red state (contract commit)

| Test | Fails with |
|---|---|
| was-live selection | the toast reads "This session is not running": nothing streams |
| disconnected selection | no "Reconnecting", no re-attach-only call |
| failed reconnect | no error and no Retry: nothing ran |
| reselection cancels | the first session's stream was never opened, so it was never let go |
| project main entry | the entry is not `aria-current` before the ensure answers |
| stopped selection (guard) | passes: nothing streams, Resume offered |

## Decisions & Trade-offs

- **Auto-reactivate on click** for was-live and unreachable sessions (operator, 2026-12-07). A stopped session needs the explicit Resume.
- **Re-attach-only for unreachable sessions:** the agent may still run on its target, so relaunching it could start a second one.
- **The home entry uses the same flow** (operator, 2026-12-07).

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

## TODO

- [x] Record initial discovery (`2026-12-07-click-to-reactivate-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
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
