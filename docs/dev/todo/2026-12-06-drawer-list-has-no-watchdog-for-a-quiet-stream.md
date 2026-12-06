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

## Root causes found and fixed (2026-12-06, `fix/watch-sessions-never-stalls`)

Each reproduced by a failing test first; recorded in full in the changeset
`docs/dev/1-WIP/2026-12-06-watch-sessions-feed-never-stalls.md`:

1. **Lifecycle race** — a watcher that attached while the last watcher left was left on a feed
   whose listing task was then aborted, with nothing to respawn it. The drawer's repair
   (close + reopen back-to-back) orders exactly that interleave. Fixed at
   `tddy-agent-launch::session_list_feed`: the departure's decision and the attach are each
   one critical section.
2. **A dead listing task** left every watcher quiet forever (`ensure_task` only checked
   `is_some`). Fixed: the task catches its own panic, breaks its watchers' streams with the
   reason, and the next watch replaces it.
3. **A failed listing was swallowed silently** (`if let Ok`). Fixed: logged, and a second
   consecutive failure breaks the watchers' streams with the reason.
4. **A lagged subscription replayed stale events after its recovery snapshot** (`drain()`
   broke on the lag notice). Fixed: the drain empties the backlog; nothing older than the
   snapshot replays.
5. **A repaired watch re-served the last listing**, not the current answer (a watch on a live
   feed never re-listed). Fixed: the feed carries a `listing_generation`; a watch opened
   mid-life nudges the feed and snapshots a listing made after it attached.
6. **A dead transport** left the stream quiet on both ends (no TCP keepalive on the daemon's
   web listener). Fixed (`tddy-coder::web_server`): every accepted connection carries TCP
   keepalive, so a dead client's connection — and every stream it held — ends at about two
   minutes in the worst case and the drawer's reconnect reopens them.

A feed can no longer go quiet without ending or erroring: what breaks it ends its watchers'
streams with the reason, which the client already handles (kept list, backoff reconnect,
error cleared on the next event).

## What would close it now

The feed **proven reliable in production** (a stretch of real use with no quiet stream and no
missing cross-host / other-orchestrator session), then the manual refresh button
(`TODO(temporary)` in `SessionDrawer`) and this record are removed together. Until then the
button stays: it is the consented stop-gap, and its repair now asks the feed to re-list, so
its snapshot is the host's current answer.
