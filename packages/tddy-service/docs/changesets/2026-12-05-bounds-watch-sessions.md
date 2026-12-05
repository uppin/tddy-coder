# 2026-12-05 — SessionService.WatchSessions: the session list as a stream

**Type:** Feature · PR [#1138](https://github.com/uppin/tddy-coder/pull/1138) (`#bounds` 6/13)

`session.proto` gains `WatchSessions(WatchSessionsRequest) returns (stream SessionListEvent)`
with `SessionListSnapshot`, `SessionRemoved` and `UnreachableSessionHosts`; the committed
TypeScript regeneration is updated with it, and the closed-world service-split tripwire learns
the method (`RESIDUAL_METHODS` 29 → 30, `SESSION_METHODS` 9 → 10). The contract and behaviour
are described in `packages/tddy-service/docs/watch-sessions.md`. `ListSessions` is unchanged.
