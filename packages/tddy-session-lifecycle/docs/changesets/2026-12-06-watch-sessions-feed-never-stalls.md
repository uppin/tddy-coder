# 2026-12-06 — The WatchSessions bridge passes the feed's errors through as-is

**Type:** Bug Fix

`DaemonSessionHost::watch_sessions` (`connection_service/svc_session_lifecycle_ports.rs`) no
longer maps the feed's stream with `.map(Ok)`: `SessionListEvents` is now
`Stream<Item = Result<SessionListEvent, Status>>`, and a feed that can no longer vouch for the
list it pushed — its listing task died, or listing this host failed twice in a row — ends its
watchers' streams with the error that says why. The browser client already handles a stream
that ends or errors (kept list, backoff reconnect, error cleared on the next event). Contract:
`packages/tddy-service/docs/watch-sessions.md`.
