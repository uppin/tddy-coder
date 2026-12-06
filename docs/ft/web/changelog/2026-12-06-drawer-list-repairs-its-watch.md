# 2026-12-06 — The sessions drawer's list repairs its watch instead of standing still until a reload

**Type:** Bug Fix

Fixed the operator-reported loss of live sessions from the sessions drawer until a page
reload. The collapse, the project-group fold and the **More** fold were innocent — they hide
rows with `display: none` and keep them mounted, and the partition/stack folding drops nothing.
The loss was the list data: since the drawer began following `WatchSessions`
(2026-12-05), `SessionManager.refresh()` — the repair signal the drawer's own actions fire
through the `requestSessionsRefresh` bridge (a session created, terminated, bulk-deleted or
closed) — returned a no-op whenever a watch was open, the two-second `ListSessions` poll was
stopped while a watcher was set, and a stream that neither ends nor errors (frames that stopped
arriving) never reconnected. Any stall or lost event in the stream left the list standing still
until a reload: rows that would have arrived after the stall — a running child of another
orchestrator, a session on another host — never appeared.

Now a repair asked for while a watch is open reconciles through the stream itself: the watch is
closed and opened fresh, and its first snapshot is the host's current answer — the same
reconciliation a tab shown again already got, and not a pull behind the stream's back. A hidden
tab asks no repair (its show reopens); a host that answered `Unimplemented` keeps its upgrade
notice. Also fixed while there: `stop()` closes the stream and `start()` re-opens it — a screen
remount no longer leaks one open watch against the daemon's one-feed-per-user registry, and a
StrictMode remount keeps following.

Known remainder: a visible tab whose stream stalls with **no** repair ask still stands still
until the next ask or a reload — closing it needs a bounded quiet-stream watchdog, a fallback
awaiting the developer's consent
(`docs/dev/todo/2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md`).

Feature: [session-drawer.md § SessionManager](../session-drawer.md#sessionmanager),
[§ Cross-Host Active Sessions](../session-drawer.md#cross-host-active-sessions).
