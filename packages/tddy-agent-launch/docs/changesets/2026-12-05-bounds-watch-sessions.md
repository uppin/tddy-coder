# 2026-12-05 — WatchSessions: one shared, pushed session list per OS user

**Type:** Feature · PR [#1138](https://github.com/uppin/tddy-coder/pull/1138) (`#bounds` 6/13)

`SessionListFeed` (`session_list_feed.rs`) lists this host's sessions on a nudge — a session
notification or a sessions-directory change — or on a 30 s fallback, diffs, and broadcasts
upserts and removals to every watcher; the listing task, diffing and peer pacing live in
`session_list_feed_task.rs`. Peers are listed once per pacing interval (15 s, doubling per
unchanged answer to 60 s) for all watchers together. Production ports — this host's
read-and-enrich listing (extracted from `list_sessions_at_session_coordinate`, shared with the
RPC), the per-peer `ListSessions` asks, the one-feed-per-user registry and the `notify`
directory watcher — live in `session_list_feed_ports.rs`.

This crate gains `notify = "7"` (the spec `tddy-daemon-rpc` already declares; no new crate
version in `Cargo.lock`). The crate's fifteen `#[path]`-mounted test modules moved to the
standard layout, byte-identical, so the restructure engine can survey callers in this crate;
the engine defect behind that stays open in
`docs/dev/todo/2026-12-05-restructure-move-item-ignores-path-attr.md`.
