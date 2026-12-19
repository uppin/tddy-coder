# 2026-12-19 — A relay that goes idle mid-stream is not reported to the forwarder

**Category:** Future enhancement
**Source:** `2026-12-19-deaf-peer-watcher-timeouts` (#1261)

`CommonRoom` reports an elapsed deadline to `PeerForwarder::on_deadline_elapsed` when a forward's
deadline expires on a unary call or on opening a relayed stream — and the LiveKit forwarder records
the peer as unanswered for the codebase-connection watcher. A relay that opens and then goes
quiet is not reported: the mid-stream idle timeout (`PEER_FORWARD_STREAM_IDLE_TIMEOUT`, 30 s)
ends the stream as an error, but no `on_deadline_elapsed` call marks the peer silent. A codebase
host that answers the open and then stops sending frames is therefore never shown disconnected.

**Why deferred:** #1261's Boundaries cover the unary and stream-open deadlines only; reporting
mid-stream idle as peer silence is a separate verdict (an idle relay is weaker evidence than an
unanswered open — a slow tool result looks the same as a dead peer until the window expires).

**What would close it:** call `on_deadline_elapsed` (or a mid-stream variant of it) on the relay's
idle-timeout arm in `CommonRoom::forward_server_stream_to_peer`, with a test where a peer opens
the stream, sends nothing for the idle window, and is recorded as unanswered.
