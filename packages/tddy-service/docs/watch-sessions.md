# WatchSessions — the pushed session list

`SessionService.WatchSessions(WatchSessionsRequest{session_token, include_peers})` streams the
session list instead of answering one poll: the first event is a `snapshot` of every session
`ListSessions` would return (with `include_peers`, the peers' too, and the unreachable hosts
named), then one `upsert` per session that appears or changes, one `removed` per session that
goes, and an `unreachable` event whenever the set of silent peers changes. The stream ends only
when the caller goes away, the daemon stops, or the feed can no longer vouch for the list it
pushed — in that last case it ends with the error that says why.

## The feed

Each daemon keeps one `SessionListFeed` per OS user (`tddy_agent_launch::session_list_feed`),
shared by every watcher of that user: ten open tabs cost what one does. The feed re-lists this
host when a session notification arrives, when the sessions directory changes (debounced
250 ms), and on a 30 s fallback, diffs the result against its state, and broadcasts the changes.
A watcher that lags the broadcast is sent a fresh snapshot instead of the events it missed, and
nothing older than that snapshot replays after it.

The stream never goes quiet: a watch opened mid-life nudges the feed and snapshots only a
listing made after it attached (its snapshot is the host's current answer, not the previous
listing's), and a feed that can no longer vouch for the list it pushed ends every watcher's
stream with the error that says so — its listing task died (the panic is caught where the feed
owns the stream, and the next watch replaces the dead task), or listing this host failed twice
in a row (one failure may pass; the 30 s fallback retries it). The feed's mutexes hold
replaceable state, so a panic while one was held poisons nothing.

Peers are listed by the feed, never per watcher: one listing per peer per pacing interval
(15 s, doubling per unchanged answer up to 60 s, back to 15 s on a change), asked with the
newest subscribed watcher's token. A peer that does not answer joins the unreachable set and
keeps its pacing. Production ports and the per-user registry live in
`tddy_agent_launch::session_list_feed_ports`; the listing task and its diffing in
`session_list_feed_task`.

## The drawer

`tddy-session-web`'s `SessionManager` follows the stream: a snapshot replaces the list,
upserts and removals patch it, and no `ListSessions` call is made while the watch is open. A
hidden tab closes its stream and resubscribes on a fresh snapshot when shown again. A failed
stream shows why, reopens with backoff (1 s doubling to 30 s, reset on the first event), and
clears the error on the next event. A host that answers `WatchSessions` with `Unimplemented`
is shown as needing an upgrade, naming the host, with no sessions — the drawer never falls
back to polling. A failed attach, or a re-attach after the terminal feed drops, retries on the
same bounded backoff (doubling from 1 s to 30 s, at most five retries, stopped by success,
deselection, the session ending, or the tab hiding) instead of waiting for the next list
change.

`ListSessions` is unchanged and remains the one-shot listing for tools and catalogs.
