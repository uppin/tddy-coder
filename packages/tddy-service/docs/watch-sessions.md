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

`ListSessions` remains the one-shot listing for tools and catalogs.

## Starts in the list

`ListSessionsRequest.include_starts` and `WatchSessionsRequest.include_starts` ask for the
caller's session starts on this host beside the sessions. A start is answered as a
`SessionStartEntry` — its task id and host, project, session type, agent, display name, target
and orchestrator session, its state (`RUNNING`, `SUCCEEDED`, `FAILED` or `CANCELLED`), the
latest line of its task log, its error, the session a succeeded start created, and its start
and finish times. Starts live in `tddy_agent_launch::session_list_starts`; the feed holds them
as its own state and diffs them by task id, emitting `start_upsert` for an entry that appears
or changes and `start_removed` for one that leaves. The feed re-lists on start-task registry
events and, at most once a second per start, on a running start's new log line. A succeeded
start is hidden once its session is in the same listing, so a watcher receives its
`start_removed` together with the session's `upsert`. A watcher that does not ask for starts
never receives a start event, and its snapshot carries no starts.

With `include_peers` as well, each peer is asked with `include_starts` in the same listing
that asks for its sessions, and answers its own starts beside them. The one-shot
`ListSessions` merges the peers' starts beside this host's own; the feed holds each peer's
starts with its sessions and diffs them per peer, emitting `start_upsert` and
`start_removed` as for its own. A start a peer lists under another daemon's id is dropped.
A peer that becomes unreachable has its starts removed, one `start_removed` each, beside
the unreachable event. While any of a peer's listed starts is `RUNNING`, that peer is
listed again at the 15 s pacing floor instead of doubling toward 60 s. Peers are asked
for starts only while a watcher asks for starts; without `include_starts`, peers are
asked exactly as for sessions alone. A peer lists only the asking caller's starts, as
this host does.

`DismissSessionStart` removes a start that ended without a session — failed or cancelled —
by forgetting its kept task (`TaskRegistry::forget`), and the feed emits `start_removed`. It
refuses a running start with `FAILED_PRECONDITION`, another OS user's start with
`PERMISSION_DENIED`, and an unknown task or one that is not a session start with `NOT_FOUND`.
