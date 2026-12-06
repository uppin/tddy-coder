# 2026-12-06 — The WatchSessions feed can no longer go quiet without ending or erroring

**Type:** Bug Fix

The sessions drawer's list stood still until a reload: a visible tab's stream stopped
delivering frames without ending or erroring, and sessions started afterwards — by another
orchestrator, or on another host — never appeared. The operator declined a client-side
watchdog; each cause was reproduced by a failing test first and fixed at the source:

- **Lifecycle race** (`tddy-agent-launch` `session_list_feed.rs`): a watcher that attached
  while the last watcher left kept a feed whose listing task was then aborted, with nothing to
  respawn it — the drawer's repair (close + reopen back-to-back) orders exactly that
  interleave. The departure's decision (decrement + take the task) and the attach (increment +
  spawn if none) are each one critical section now.
- **A dead listing task** left every watcher quiet forever (`ensure_task` only checked
  `is_some`): the task catches its own panic, breaks its watchers' streams with the reason,
  and the next watch replaces it (`is_finished`).
- **A failed listing was swallowed silently** (`session_list_feed_task.rs` `if let Ok`): now
  logged, and a second consecutive failure breaks the watchers' streams with the reason.
- **A lagged subscription replayed stale events after its recovery snapshot** (`drain()` broke
  on the lag notice): the drain empties the backlog; nothing older than the snapshot replays.
- **A repaired watch re-served the last listing**, not the current answer: the feed carries a
  `listing_generation` (a watch channel bumped under the state lock after every successful
  listing); a watch opened mid-life nudges the feed and snapshots a listing made after it
  attached.
- **A dead transport** left the stream quiet on both ends (`tddy-coder` `web_server.rs`): the
  web listener's accepted connections now carry TCP keepalive (idle 60 s, probe every 10 s,
  5 unanswered probes), so a dead client's connection — and every stream it held — ends at
  about two minutes in the worst case and the drawer's reconnect reopens them. `tddy-coder`
  gains `socket2 = "0.6"` (already in `Cargo.lock` via hyper-util; operator-consented).

A feed that can no longer vouch for the list it pushed ends its watchers' streams with the
reason; `SessionListEvents` is `Stream<Item = Result<SessionListEvent, Status>>` and the
bridge in `tddy-session-lifecycle` passes it through as-is. The browser client already handles
a stream that ends or errors (kept list, backoff reconnect, error cleared on the next event).
The feed's mutexes are taken poisoning-tolerantly (`feed_lock`) — they hold replaceable state,
so a panic while one was held must not silence every later user.

`session_list_feed.rs` measured 302 → 521 production lines (over the 500 budget); the split is
deferred with the operator's standing consent, recorded in
`docs/dev/todo/2026-12-06-session-list-feed-over-the-file-length-budget.md`. The declined
watchdog record (`docs/dev/todo/2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md`)
is narrowed to production proof, not deleted: the manual refresh button stays until the feed
is proven reliable in production. Behaviour and contract:
`packages/tddy-service/docs/watch-sessions.md`.
