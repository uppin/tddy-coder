# 2026-12-08 — The manager announces a main's start, names an end's cause, and a close stops without holding

**Type:** Fix · `#live-truth` 1/5, PR [#1180](https://github.com/uppin/tddy-coder/pull/1180)

`agent_end.rs`: a main terminal registering — spawn, resume, re-attach, all through `spawn_tool_on` —
announces `AgentStart { session_id, os_user }` on `CliSessionManager::agent_starts()`.
`AgentEnd` gains `cause: AgentEndCause` (`Exited`, `Stopped`, `Shutdown`): the announcing cleanup
reads a shutdown flag `kill_all` sets before cancelling (`Shutdown`), a stop's cancelled main reads
`Stopped`, everything else `Exited`; the detach watcher's ends are always `Exited`.

`terminals.rs`: `stop_session_unheld(session_id)` — the stop a close runs — stops the session's
watchers (`Watchers::stop_all_of`) and, through the `unheld` mark `begin_unheld_stop` inserts into the
watcher registry, refuses a watcher for the clients the stop cancels (`Watchers::start`) and skips
their settling hold (`DetachWatch::settling`). A main registering for the session again clears the
mark. Full record:
[`docs/dev/changesets/2026-12-08-agent-run-record.md`](../../../dev/changesets/2026-12-08-agent-run-record.md).
