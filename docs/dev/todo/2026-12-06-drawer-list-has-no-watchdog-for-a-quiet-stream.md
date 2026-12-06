# The sessions drawer's list has no watchdog for a watch that stalls with no repair ask

**Detected:** 2026-12-06, planning `fix/drawer-keeps-live-sessions` (the operator's
"drawer loses live sessions until a reload" report).

`SessionManager` (`packages/tddy-session-web/src/sessionManager.ts`) now reconciles its
`WatchSessions` stream when a repair is asked for (`refresh()` — the bridge a created, closed,
terminated or bulk-deleted session fires) and when the tab is shown again. What still has no
trigger is a **visible** tab whose stream stalls — frames stop arriving without the stream ending
or erroring (no deadline is set on the watch call) — and no session action follows: the list then
stands still until the next repair ask or a reload.

Closing it means a bounded quiet-stream watchdog (close-and-reopen the watch after N seconds of
silence) — a fallback, which this repo adds only with the developer's explicit consent. Until
consented, the repair signals above are the drawer's coverage.

## What would close it

A consented, bounded quiet-stream watchdog in `SessionManager`: while visible and unblocked, a
watch that has delivered nothing for N seconds is closed and re-opened (the repair path's own
mechanism), with a unit test pinning the cadence like `TerminalClaimRetry.cy.tsx` does for the
terminal claim.
