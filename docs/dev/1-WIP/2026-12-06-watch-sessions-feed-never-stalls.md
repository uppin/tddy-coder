# Changeset: the `WatchSessions` feed can no longer go quiet without ending or erroring

**Date**: 2026-12-06
**Status**: 🚧 In Progress
**Type**: Bug Fix

## Affected Packages

`tddy-agent-launch` (the feed), `tddy-session-lifecycle` (the bridge), `tddy-coder` (the web
listener)

## Related Feature Documentation

- [docs/ft/web/session-drawer.md](../../ft/web/session-drawer.md) — § Cross-Host Active Sessions,
  § SessionManager (the repair and the manual refresh button)
- The declined watchdog and its history:
  `docs/dev/todo/2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md`

## Background

The sessions drawer's list stands still until a reload: a **visible** tab's `WatchSessions`
stream stops delivering frames without ending or erroring, and sessions started afterwards —
by another orchestrator, or on another host — never appear. The operator declined a
client-side watchdog (a close-and-reopen fallback) and asked for the root causes instead
([the TODO record](../todo/2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md)).

## Summary

Six causes, each reproduced by a failing test before it was fixed; every fix is at the source,
so a stall is now impossible or surfaces as an error the client already handles (the drawer
reconnects with backoff on a stream that ends or errors, and keeps the last good list):

1. **A watcher attached while the last watcher left kept a feed whose listing task was then
   aborted — and nothing ever respawned it** (`tddy-agent-launch`
   `session_list_feed.rs`). `WatcherGuard::drop` computed "last watcher" in one lock
   acquisition and aborted the task in a second; `watch()` read `had_task` in its own
   acquisitions and kept the old task. The drawer's repair — `closeWatch()` + `openWatch()`
   back-to-back on every session action and every manual refresh — orders exactly that
   interleave, so the new watch attached to a task about to be aborted: the stream then sat
   quiet forever, until the next repair ask or a reload. **Fix**: the departure's decision
   (decrement + take the task) and the attach (increment + spawn if none) are each one
   critical section (`release_watcher` / `attach`), so no interleaving can kill a task a
   watcher was served.
2. **A dead listing task left every watcher quiet forever.** The task's `JoinHandle` stayed
   `Some` after it finished, `ensure_task` only checked `is_some`, and a watcher blocked in
   `rx.recv()` on a live `tx` never learns. **Fix**: the spawned task catches its own panic
   (`catch_unwind`), breaks every watcher's stream with the reason (below), and the next
   `watch()` replaces a finished task (`is_finished` check in `attach`).
3. **A failed listing of this host was swallowed silently** — `if let Ok(new)`, no log, no
   event. A persistent failure (the listing runs under `spawn_worker_request_timeout`) left
   the watchers on a stale list with no signal. **Fix**: the failure is logged, and a second
   consecutive failure breaks the watchers' streams with the reason; one failure may pass
   and is retried by the existing 30 s fallback.
4. **A lagged subscription replayed stale events after its recovery snapshot** — `drain()`
   broke on `TryRecvError::Lagged` and left the retained backlog queued, so upserts and
   removals older than the recovery snapshot flowed after it and could revert the list until
   the next change to those sessions. **Fix**: the drain continues past the lag notice until
   the queue is empty; everything older than the snapshot is dropped with it.
5. **A repaired watch re-served the last listing, not the host's current answer** — `watch()`
   on a live feed never re-listed, so the manual refresh button (and every session-action
   repair) showed a snapshot up to 30 s old; a session started without a notification (another
   orchestrator) seemed not to appear. **Fix**: the feed carries a `listing_generation` watch
   channel, bumped after every successful listing under the state lock; a watch opened
   mid-life nudges the feed and snapshots only a listing made after it attached. The snapshot
   is genuinely "the host's current answer" now.
6. **A dead transport left the stream quiet on both ends.** The web listener accepted
   connections with no TCP keepalive: a client that goes silent without ending its streams
   (a laptop asleep, a dropped NAT or proxy mapping) left the connection half-open
   indefinitely — the daemon only learns a connection died when it writes, and a quiet feed
   writes nothing. **Fix** (`tddy-coder` `web_server.rs`): every accepted connection carries
   TCP keepalive (idle 60 s, probe every 10 s, 5 unanswered probes), so the kernel detects
   the dead connection at about two minutes in the worst case and closes it; every stream it
   carried ends and the drawer's existing reconnect reopens them. This adds `socket2 = "0.6"`
   to `tddy-coder` (already in `Cargo.lock` via hyper-util; operator-consented).

**Watchers' streams now carry errors**: `SessionListEvents` is
`Stream<Item = Result<SessionListEvent, Status>>` — a feed that can no longer vouch for the
list it pushed (dead task, persistent listing failure) ends each watcher's stream with the
reason, which the bridge (`tddy-session-lifecycle`
`svc_session_lifecycle_ports.rs`) now passes through as-is (the `.map(Ok)` is gone) and the
browser client already handles (`SessionManager` shows why, keeps the last good list,
reconnects with backoff, clears the error on the next event). The feed's mutexes are taken
poisoning-tolerantly (`feed_lock`) — they hold replaceable state (a snapshot, counters, a
reason), so a panic while one was held must not silence every later user.

## Technical Changes (dev docs)

- `packages/tddy-service/docs/watch-sessions.md` — State A: "The stream ends only when the
  caller goes away or the daemon stops." State B: the stream also ends with an error when the
  feed can no longer vouch for its list (its listing task died, or the listing keeps failing
  across two attempts), and a watch opened mid-life snapshots a listing made after it
  attached.
- `docs/ft/web/session-drawer.md` — § Cross-Host Active Sessions: the feed paragraph gains
  the same contract; § SessionManager: the repair's snapshot is a listing made after the
  reopen (not the previous one), and the manual refresh button's `TODO(temporary)` stands
  until the feed is proven reliable in production.

## Acceptance Tests

`tddy-agent-launch` `tests/session_list_feed_acceptance.rs` (all red before their fixes):

- `a_watchers_stream_ends_with_an_error_when_the_feeds_listing_task_dies`
- `a_watch_opened_after_the_listing_task_died_gets_a_fresh_snapshot`
- `a_watcher_is_told_when_the_feed_cannot_list_this_host`
- `a_reopened_watch_snapshots_the_hosts_current_answer_not_the_last_listing`

`tddy-agent-launch` `session_list_feed.rs` `#[cfg(test)]` (internals-level):

- `a_watcher_that_attaches_while_the_last_watcher_leaves_keeps_a_live_feed`
- `a_watcher_recovering_from_a_lagged_backlog_does_not_replay_stale_events_after_its_snapshot`

`tddy-coder` `web_server.rs` `#[cfg(test)]`:

- `an_accepted_web_connection_keeps_alive_so_a_dead_client_ends_its_streams`

## Decisions & Trade-offs

- **A stream error, not a new proto event, carries the breakage**: the client's existing
  error handling (message, kept list, backoff reconnect, error cleared on the next event) is
  reused; no proto or client change.
- **One failed listing stays silent; a second consecutive one breaks the watchers**: the
  feed's fallback already retries at 30 s, so a single hiccup costs at most one interval of
  staleness; two in a row is a feed that cannot vouch for its list.
- **A watch opened mid-life nudges the feed** (coalesced through the existing `Notify`): the
  cost is one shared listing per attach burst, not per watcher.
- **TCP keepalive values** (60 s idle / 10 s interval / 5 retries) bound detection at about
  two minutes; keepalive probes are negligible on loopback and LAN.
- **Deferred (recorded, not done)**: the feed does not emit an application-level keepalive
  event; a periodic frame would prevent intermediary idle-timeout drops before they happen,
  but costs a proto variant and client churn for paths the TCP keepalive already bounds.
  Revisit if a deployment behind an aggressive proxy reports stalls.

## References

- `docs/dev/todo/2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md` — the declined
  watchdog, narrowed to production proof
- PR #1166 (the drawer repairs its watch), PR #1169 (the manual refresh button)
