# 2026-12-06 — The sessions drawer's list repairs its watch instead of standing still until a reload

**Type:** Bug Fix

`SessionManager` (`src/sessionManager.ts`) reconciles its `WatchSessions` stream when a repair
is asked for: with a watcher set, `refresh()` closes the watch and opens it fresh, and the fresh
open's first snapshot is the host's current answer — instead of the no-op it returned since the
drawer began following the stream (2026-12-05), which left the list standing still until a
reload whenever the stream stalled or lost an event (polling is stopped while a watcher is set,
and a stream that neither ends nor errors never reconnects). A hidden tab asks no repair; a host
that answered `Unimplemented` keeps its upgrade notice. `setFetcher()` no longer forces a
refresh while a watch is open. `stop()` closes the stream and `start()` re-opens it — a screen
remount no longer leaks one open watch against the daemon's one-feed-per-user registry, and a
StrictMode remount keeps following.

Tests: `sessionManager.test.ts` +4 (reconcile on repair; hidden tab asks no repair and
reconciles on show; an `Unimplemented` host keeps its notice; stop closes, start re-opens) and
`SessionsDrawerKeepsLiveSessions.cy.tsx` (2 scenarios) pinning that selecting a row and
collapsing/re-expanding a project group never lose a live row — the other orchestrator's running
child and the peer host's live session included.

Feature: [docs/ft/web/session-drawer.md](../../../docs/ft/web/session-drawer.md) § SessionManager.
