# Changeset: the terminal claim retries instead of going quiet (n59)

**Date**: 2026-12-06
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 3 — two packages, in-memory-backend Cypress tests, a shared retry helper and a
retry cycle with timers behind a user-facing action

## Problem (work item n59)

The session view shows **"Controlled by another screen"** with an *empty* screen id, and
**Claim terminal** appears to do nothing until a reload. Three defects in
`useTerminalControl` combine into that:

1. `autoClaimControl` swallows its error: when the claim RPC fails (or the daemon never
   answers), the screen is left a watcher with no holder named and no word of why — the
   overlay then renders "Controlled by another screen" against an empty id, because the
   overlay cannot tell "held by someone" from "my claim failed".
2. The auto-claim is a single shot: one failed attempt and the screen never tries again.
3. `watchControlLease` ends quietly — a dropped lease feed leaves stale control state until
   a reload; claim RPCs have no timeout, so a hung daemon hangs the claim forever.

Scope addition (operator, n59 point 5): the session **Resume** button shows no spinner while a
resume runs, and a failed resume is a dead end — one rejection and the operator must click
again themselves.

## State B

- `TerminalControlState` carries `failure: string | null` — why the last auto-claim attempt
  failed *when the holder was unknown*. Cleared once a claim is granted or a holder is named.
- `TerminalControlOverlay` shows the holder only when one exists (`holderScreenId` non-empty);
  with nobody holding it shows the failure text (auto-claim's `claimFailure`, else the manual
  claim's `claimError`), or a neutral "Claiming control…" while the first attempt is in
  flight. The holder line and its `terminal-control-holder` element render only when held.
- The auto-claim loops while nobody holds the lease: `steal: false` claims retried on a
  capped exponential back-off (1 s doubling to 30 s) with ±50% jitter, stopping once a claim
  is granted or another screen is named as the holder. It restarts on session change or
  reconnect (the effect's own keys), and again when the lease feed reports the lease free
  after a holder was named — the same "keep retrying while nobody holds it" condition.
- Every claim RPC — the auto-claim's and the manual steal's alike — is bounded by a timeout
  (`CLAIM_TIMEOUT_MS`, 10 s, `DEADLINE_EXCEEDED`); a hung daemon fails the attempt like any
  other failure instead of hanging the screen forever.
- The lease watch re-subscribes with the same capped exponential back-off plus jitter when
  its stream ends — cleanly or with an error — for as long as the screen is mounted.
- One shared back-off helper (`tddy-terminal-web` `lib/retryBackoff.ts`, capped doubling with
  ±50% jitter) behind both operator-visible retries: the claim and the resume. The session
  web's own `reconnectBackoff.ts` keeps its deterministic no-jitter shape for the
  `WatchSessions` reconnect and the attach retry, whose tests pin exact delays.
- The **Resume** button (`ResumeButton`, used by the main pane's toolbar and the inspector's
  details tab) shows a spinner and is disabled while a resume attempt runs.
- A failed resume starts a retry cycle (`useResumeRetryCycle`): the same attempt re-fires on
  the shared back-off until it lands, the selection changes, or the operator cancels it. While
  the cycle is active the drawer shows a notice (`ResumeRetryNotice`) with the current error,
  a "retrying in Ns" countdown, and a Cancel button; the pane's error slot stays quiet so the
  failure is said in one place. A direct `resume()` call (the dormant-agent toast's action)
  keeps its immediate, no-cycle behaviour.

## Package docs to update at wrap

- `packages/tddy-terminal-web/docs/README.md` (control section, if it describes the
  auto-claim) — the claim loops, is bounded, and the watch resubscribes.
- `packages/tddy-session-web/docs/README.md` (overlay, if described) — the overlay's
  held / unheld rendering.

## Files

- `packages/tddy-terminal-web/src/useTerminalControl.ts`
- `packages/tddy-terminal-web/src/terminalControlState.ts`
- `packages/tddy-terminal-web/src/lib/retryBackoff.ts` (new — the shared back-off)
- `packages/tddy-session-web/src/TerminalControlOverlay.tsx`
- `packages/tddy-session-web/src/SessionRuntime.tsx` (wiring only)
- `packages/tddy-session-web/src/resumeRetryCycle.ts` (new — the resume retry cycle)
- `packages/tddy-session-web/src/ResumeRetryNotice.tsx` (new)
- `packages/tddy-session-web/src/ResumeButton.tsx` (new — spinner + disabled while resuming)
- `packages/tddy-session-web/src/useSessionsDrawerPaneActions.ts` (the cycle behind handleResume)
- `packages/tddy-session-web/src/SessionsDrawerScreen.tsx`, `SessionMainPane.tsx`,
  `SessionInspectorDrawer.tsx`, `SessionInspectorDetailsTab.tsx` (wiring only)
- `packages/tddy-session-web/cypress/support/rpc/terminalClaimBackend.ts` (new)
- `packages/tddy-session-web/cypress/component/TerminalClaimRetry.cy.tsx` (new)
- `packages/tddy-session-web/cypress/component/SessionResumeRetry.cy.tsx` (new)
- `packages/tddy-session-web/cypress/support/testIds.ts`, `…/pages/terminalControlPage.ts` (ids)

## Validation note

The single local build/test slot on this machine is held by #bounds, so the red step was not
executed locally: the new spec is typechecked (`tsc`) and its failure against the current
code follows by construction (no retry loop exists; the overlay always renders
"Controlled by another screen"). First execution is on CI (`#forcebuild` on the draft PR).
