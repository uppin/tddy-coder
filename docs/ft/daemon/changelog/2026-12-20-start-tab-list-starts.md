# 2026-12-20 — The session list carries the starts still becoming sessions

With `include_starts`, `ListSessions` and `WatchSessions` answer the caller's session starts on
this host beside the sessions: each start's state, latest progress line and error, and the
session a succeeded start created. A succeeded start leaves the list once its session is
listed; a failed or cancelled start stays until its owner removes it with the new
`DismissSessionStart`, which forgets the kept start task. Callers that do not ask for starts
see no change. The full description is
[background tasks § Session starts run as tasks](../background-tasks.md) and
[WatchSessions — the pushed session list](../../../../packages/tddy-service/docs/watch-sessions.md).
Shipped in [#1275](https://github.com/uppin/tddy-coder/pull/1275) (`#start-tab` 3/8).
