# 2026-12-20 — The session list carries peers' starts

**Type:** Feature

A peer asked with `include_starts` answers its own starts beside its sessions:
`PeerSessionLister::list_peer(peer, include_starts)` returns a `PeerListing`
(`sessions`, `starts`), `ProductionPeerLister` forwards `include_starts` to the
peer, and `PeerSessions.starts` merges into the one-shot `ListSessions` answer
beside this host's own starts. The feed holds each peer's starts with its
sessions and diffs them per peer, emitting `start_upsert` / `start_removed` as
for its own; a start listed under another daemon's id is dropped, an
unreachable peer's starts are removed beside its unreachable event, and a peer
holding a running start is re-asked at the 15 s pacing floor instead of
doubling toward 60 s. Peers are asked for starts only while a watcher asks for
starts. The wire behaviour is
[tddy-service's watch-sessions.md](../../../tddy-service/docs/watch-sessions.md)
§ Starts in the list. Cross-package record:
[start-tab peer-starts](../../../../docs/dev/changesets/2026-12-20-start-tab-peer-starts.md).
