# The sessions drawer's list has no watchdog for a watch that stalls with no repair ask

**Detected:** 2026-12-06, planning `fix/drawer-keeps-live-sessions` (the operator's
"drawer loses live sessions until a reload" report).

`SessionManager` (`packages/tddy-session-web/src/sessionManager.ts`) reconciles its
`WatchSessions` stream when a repair is asked for (`refresh()` — the bridge a created, closed,
terminated or bulk-deleted session fires), when the tab is shown again, and — since the manual
refresh button — when the operator clicks the drawer's refresh button. What still has no trigger
is a **visible** tab whose stream stalls — frames stop arriving without the stream ending or
erroring (no deadline is set on the watch call) — and no session action follows: the list then
stands still until the next repair ask or a reload.

**Decision (operator, 2026-12-06): the quiet-stream watchdog is declined.** A close-and-reopen
watchdog is a fallback, and this repo adds fallbacks only with explicit consent — which was not
given. The stream is to be made flawless instead: the root cause of a feed that can go quiet
without ending or erroring is to be found and fixed, so no client-side watchdog is ever needed.

The consented stop-gap in the meantime is the **manual refresh button** beneath the drawer's
session list (`SessionDrawer`, marked `TODO(temporary)`): it asks for the repair that already
exists (`SessionManager.refresh()` re-opens the watch so its fresh snapshot reconciles the list)
and shows a spinner until the repair settles. It is to be **removed once the feed is proven
reliable** — or earlier, when the root cause below is fixed.

## What would close it

The root cause fixed: a `WatchSessions` feed can no longer go quiet without ending or erroring —
the stalled frame is detected and the stream is closed (or re-opened) by the layer that owns the
stream, not by a client-side polling fallback. Once the feed is proven reliable in production, the
manual refresh button (`TODO(temporary)` in `SessionDrawer`) and this record are removed together.
