# 2026-12-08 — A session whose target cannot be asked lists as unreachable, never live

**Type:** Bug Fix · `#live-truth` 3/5, PR [#1182](https://github.com/uppin/tddy-coder/pull/1182)

`LiveSessions` carries an unreachable set beside its live ids — `with_unreachable` records a
snapshot's held-but-unanswerable sessions, `is_unreachable` asks it, and `may_be_running` answers
live-or-unreachable for a surface that must not act on a possibly-running agent. The union keeps both
snapshots' unreachable sessions. The live ids are untouched: a session held unreachable is never live.
