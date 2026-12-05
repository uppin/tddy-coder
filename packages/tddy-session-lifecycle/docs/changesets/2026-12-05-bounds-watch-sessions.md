# 2026-12-05 — WatchSessions served over the host's one feed per OS user

**Type:** Feature · PR [#1138](https://github.com/uppin/tddy-coder/pull/1138) (`#bounds` 6/13)

`DaemonSessionHost` overrides `SessionHandler::watch_sessions`: it authenticates as
`ListSessions` does, takes the user's shared feed from `SessionListFeeds` (the registry this
host now holds and hands to every `LaunchSessions`), records the caller's token for the peer
lister, subscribes the new feed to the session-notification bus, and streams the feed's events.
The `SessionHandler` default stays `Unimplemented` for hosts that serve no list of their own.

Code issues reconciled by measurement:

- `oversized-file-connection-service` — **narrowed, stays open**: +2 by `git diff --numstat`
  (the `session_list_feeds` field with its one-line doc; the accepted minimum on the host
  struct), recorded in the record's measurement update of 2026-12-05.
