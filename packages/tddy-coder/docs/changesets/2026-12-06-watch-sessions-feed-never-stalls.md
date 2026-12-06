# 2026-12-06 — The web listener's accepted connections carry TCP keepalive

**Type:** Bug Fix

`serve_web_bundle_with_shutdown` (`src/web_server.rs`) taps every accepted connection
(axum's `ListenerExt::tap_io`) and enables TCP keepalive — idle 60 s, probe every 10 s,
5 unanswered probes — plus `TCP_NODELAY`. A client that goes silent without ending its streams
(a laptop asleep, a dropped NAT or proxy mapping) otherwise leaves every stream it held open
on both ends with no end and no error: the daemon only learns a connection died when it
writes, and a quiet feed writes nothing. The kernel probing turns that dead connection into a
closed one at about two minutes in the worst case, so every stream it carried ends and the
drawer's existing reconnect reopens them. Gains `socket2 = "0.6"` (already in `Cargo.lock` via
hyper-util; operator-consented).
