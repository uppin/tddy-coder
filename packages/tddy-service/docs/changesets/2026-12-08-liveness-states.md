# 2026-12-08 — A session whose target cannot be asked lists as unreachable, never live

**Type:** Bug Fix · `#live-truth` 3/5, PR [#1182](https://github.com/uppin/tddy-coder/pull/1182)

`session.proto` gains `enum SessionLiveness` (`UNSPECIFIED`, `LIVE`, `UNREACHABLE`, `WAS_LIVE`,
`STOPPED`) and `SessionEntry.liveness = 46`. `LIVE` is exactly when `is_active`; `UNREACHABLE` while
a detach watcher holds the session but cannot ask its location; `WAS_LIVE` when nothing holds it but
its run is recorded running; `STOPPED` otherwise. A daemon that predates the field sends
`UNSPECIFIED`, and a consumer that cannot read it reads `is_active` as before.
