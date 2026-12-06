# 2026-12-06 — The WatchSessions feed can no longer go quiet without ending or erroring

**Type:** Bug Fix

`SessionListFeed` (`session_list_feed.rs`) and its listing task (`session_list_feed_task.rs`)
were fixed at the source for every way a feed could go quiet without ending or erroring — each
reproduced by a failing test first:

- A watcher that attached while the last watcher left kept a feed whose listing task was then
  aborted, with nothing to respawn it (the drawer's repair orders exactly that interleave):
  the departure's decision and the attach are each one critical section now.
- A dead listing task left every watcher quiet forever: the task catches its own panic, breaks
  its watchers' streams with the reason, and the next watch replaces it (`is_finished`).
- A failed listing of this host was swallowed silently: logged, and a second consecutive
  failure breaks the watchers' streams with the reason.
- A lagged subscription replayed stale events after its recovery snapshot: the drain empties
  the backlog; nothing older than the snapshot replays.
- A repaired watch re-served the last listing, not the current answer: the feed carries a
  `listing_generation` (bumped under the state lock after every successful listing); a watch
  opened mid-life nudges the feed and snapshots a listing made after it attached.

`SessionListEvents` is now `Stream<Item = Result<SessionListEvent, Status>>`: a feed that can
no longer vouch for the list it pushed ends its watchers' streams with the reason, which the
browser client already handles. The feed's mutexes are taken poisoning-tolerantly
(`feed_lock`) — they hold replaceable state, so a panic while one was held must not silence
every later user.

`session_list_feed.rs` measured 302 → 521 production lines (over the 500 budget); the split is
deferred with the operator's standing consent, recorded in
`docs/dev/todo/2026-12-06-session-list-feed-over-the-file-length-budget.md`.
