# 2026-12-06 — The sessions drawer's manual refresh button — a stop-gap for a quiet watch

**Type:** Feature

`SessionDrawer` renders a manual refresh icon button beneath the session list
(`sessions-drawer-refresh-btn`), wired through `SessionsDrawerScreen` and
`useSessionsDrawerSessionList` to the manager's `refresh()`. Clicking it re-opens the drawer's
`WatchSessions` watch — the repair that already exists — and the button shows a spinner and
refuses further clicks until the repair settles. To make that observable, `refresh()`'s watch
path now honors its documented contract: the promise settles when the reopened watch applies its
first event, when it fails, when it ends, when the host is `Unimplemented`, or when the watch is
closed again — not immediately, and never on a quiet reopened stream. The React binding for the
store moved from `sessionManager.ts` into its own `useSessionManager.ts` (the 500-line
file-length gate; mechanical move).

**This is a temporary stop-gap**, marked `TODO(temporary)` in `SessionDrawer`: it is to be
removed once the `WatchSessions` feed is proven reliable. The operator declined the
quiet-stream watchdog fallback; the feed's root cause is to be fixed instead
([docs/dev/todo/2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md](../../../../docs/dev/todo/2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md)).

Tests: `sessionManager.test.ts` +2 (a repair settles only once the snapshot is applied; settles
when the reopened watch fails) and `SessionsDrawerManualRefresh.cy.tsx` (2 scenarios: the click
reconciles the list through a fresh watch; the spinner and disabled state while held in flight).

Feature: [docs/ft/web/session-drawer.md](../../../docs/ft/web/session-drawer.md) § SessionManager.
