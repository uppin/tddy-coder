# 2026-12-04 — SessionsDrawerScreen.tsx is over its 500-line budget

**Category:** Oversized file (non-test source)
**Source:** PR #1106 (n34, NewSessionModal), `/pr-wrap` step 3.5 file-length gate.

`packages/tddy-session-web/src/SessionsDrawerScreen.tsx` measured **510 → 551 production lines**
(merge-base with `origin/master` → HEAD, whole file): the screen was already 10 lines over when n34
branched, and n34 grew it by 41 — the New-session modal's screen-side state and handlers (the
return route the modal opened over, the More-options hand-off, the started-session notice) plus the
props they reach the detail pane and `SessionMainPane` through.

**Why deferred:** the operator pre-approved deferring splits for files crossing the budget in this
PR ("Files crossing 500 lines: deferring the split to `docs/dev/todo/` is approved"), and the
natural seam is one n34 did not open: the screen's create-mode and modal state is one slice of a
composition that already delegates to `useSessionsDrawer*` hooks — the split wants those handlers
lifted into a `useSessionsDrawerNewSession` hook beside them, not a move done inside a feature PR
that is still in review.

**What closing it takes:** lift the modal state block (the `newSessionReturnRef` / `createNotice` /
`createInitialValues` state and the five handlers that wrap the screen actions) into a
`useSessionsDrawerNewSession` hook, taking it and the `sessionPane`'s create props back under 500.
Green baseline: the drawer's component specs (`SessionsDrawer*`, `SessionMainPaneCreateInitialValues`).
