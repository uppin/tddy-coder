# 2026-12-05 — The sessions drawer follows a pushed WatchSessions stream instead of polling

**Type:** Feature · PR [#1138](https://github.com/uppin/tddy-coder/pull/1138) (`#bounds` 6/13)

`SessionService.WatchSessions` streams the session list: a snapshot, then an upsert per session
that appears or changes, a removal per session that goes, and the unreachable peers whenever
that set changes. The daemon keeps one `SessionListFeed` per OS user
(`tddy_agent_launch::session_list_feed`, ports and registry in `session_list_feed_ports`, the
listing task in `session_list_feed_task`), re-listed on a session notification, a
sessions-directory change, or a 30 s fallback; peers are listed once per pacing interval
(15 s backing off to 60 s) for every watcher together. `DaemonSessionHost` serves the RPC over
the feed; the sessions drawer follows the stream, closes it while hidden, reconnects with
backoff, and shows a host without the RPC as needing an upgrade rather than polling it. The
drawer previously polled `ListSessions` every 2 s per tab (71k calls in 51 h); `ListSessions`
itself is unchanged. Behaviour and contract: `packages/tddy-service/docs/watch-sessions.md`.

`tddy-agent-launch` gains one dependency edge, `notify = "7"` (the same spec `tddy-daemon-rpc`
already declares; `Cargo.lock` gains no new crate version) for the sessions-directory watcher.

File length, by the production-line counter: `session_list_feed.rs` 528 → 302 (listing task
moved out by the engine), `session_coordinate_handlers.rs` 499 → 497 (the feed's user helpers
moved to the ports module). Both splits are engine moves (`tddy-tools restructure`), enabled
by first normalizing the crate's fifteen `#[path]`-mounted test modules to the standard layout
(byte-identical, 469 lib tests before and after) — the engine's caller survey refuses a crate
carrying them; the underlying engine defect stays open in
`docs/dev/todo/2026-12-05-restructure-move-item-ignores-path-attr.md`.

Code issues reconciled by measurement:

- `oversized-file-connection-service` (`tddy-session-lifecycle`) — **narrowed, stays open**:
  this PR adds +2 (`git diff --numstat`) — the `session_list_feeds` field on `DaemonSessionHost`
  with its one-line doc, the minimum that must sit on the host struct (operator-accepted
  2026-12-05); the new measurement row is in the record.

Decisions taken during the wrap: the two `SessionsDrawerVisibleErrorsAcceptance` Cypress tests
that drove the old poll mechanics were migrated to stream mechanics with equal assertions
(error beside the kept last-good list; the next successful event clears it), names and intent
kept; the trait default for `watch_sessions` stays `Unimplemented` for non-daemon hosts.
