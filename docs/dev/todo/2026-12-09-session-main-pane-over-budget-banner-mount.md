# SessionMainPane.tsx is over the 500-line budget, and this PR grew it

**Deferred:** 2026-12-09 by `/pr-wrap` step 3.5 file-length gate, **with operator consent**
(standing rule: no file splits outside sweep PRs).
**Location:** `packages/tddy-session-web/src/SessionMainPane.tsx`
**Category:** oversized-file
**Detected:** 2026-12-09 — 500 → 510 production lines: `#key-unlock` 2/7 (#1188) mounted
`PendingPassphraseItem` (`variant="banner"`) into the session view.

## What would close it

A hand split of the session-view composition root into sibling modules (mechanical moves, no
behaviour change, same tests green) — `SessionMainPane.tsx` is a composition root in the same shape
as `SessionsDrawerScreen.tsx` (see
`packages/tddy-session-web/docs/code-issues/oversized-file-sessions-drawer-screen.md`). The banner
mount this PR added is the shape every later `#key-unlock` node's session-view surface will repeat,
so the split should land before the next node grows the file further.

## Why deferred

The operator's standing rule defers file splits to sweep PRs; the split inside #1188 would churn a
stacked diff that nodes n4–n7 build on.
