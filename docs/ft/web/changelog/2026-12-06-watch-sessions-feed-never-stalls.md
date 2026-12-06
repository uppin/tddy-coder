# 2026-12-06 — The WatchSessions feed never goes quiet

The sessions drawer's list stood still until a reload: a visible tab's stream stopped
delivering frames without ending or erroring, and sessions started afterwards — by another
orchestrator, or on another host — never appeared.

- The daemon's `WatchSessions` feed (`tddy-agent-launch`) was fixed at the source for every
  way it could go quiet: a lifecycle race that left a just-attached watcher on an aborted
  listing task (ordered exactly by the drawer's repair), a dead listing task, a silently
  swallowed listing failure, and a lagged subscription replaying stale events after its
  recovery snapshot. A feed that can no longer vouch for its list now ends its watchers'
  streams with the reason, and a repaired watch snapshots a listing made after it reopened —
  the host's current answer, not the previous one.
- The daemon's web listener (`tddy-coder`) enables TCP keepalive on every accepted
  connection, so a dead client's connection — and every stream it held — ends at about two
  minutes in the worst case and the drawer's reconnect reopens them.

The drawer itself is unchanged: it already reconnects with backoff on a stream that ends or
errors and keeps the last good list. The manual refresh button stays as the consented
stop-gap until the feed is proven reliable in production
(`docs/dev/todo/2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md`).
