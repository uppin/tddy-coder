# 2026-11-29 — `LiveSessions::ids`

**Type:** Bug Fix

`live_sessions.rs`: `LiveSessions::ids()` answers every live session id in no order. A close of a
session reads it over the other sessions' records to tell whether another live session works in
the worktree it is about to remove — a worktree someone else still works in is never removed,
whatever the closing session's own record says.
