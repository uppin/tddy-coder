# 2026-12-08 — A session's agent run is recorded, so an ended or closed session is never re-attached

**Type:** Fix · `#live-truth` 1/5, PR [#1180](https://github.com/uppin/tddy-coder/pull/1180)

A session's directory records its main agent's run in the file `agent-run` — `running <rfc3339>` from
the moment its main agent starts, resumes or is re-attached, `ended <rfc3339> <outcome>` once its end
is confirmed. A daemon shutdown is not an end: the ends `kill_all` causes announce `Shutdown` and the
record stays `running`, so the next daemon may reactivate the session. An end confirmed from a
`running` record stamps `.session.yaml` `updated_at` with the stop time
(`2026-11-24-session-stop-time-not-recorded`, resolved here and deleted from the backlog).

- `tddy-changeset`: the `agent_run_record` module — `AgentRun`, `record_agent_running_on`,
  `record_agent_ended_on`, `agent_run_on`, `AGENT_RUN_RECORD`. A file beside `.session.yaml`, not a
  field of it, for the reason `worktree-removed` is: `SessionMetadata` is `deny_unknown_fields`.
- `tddy-cli-sessions`: a main registering — spawn, resume, re-attach — announces
  `AgentStart { session_id, os_user }` on `agent_starts()`; `AgentEnd` carries
  `AgentEndCause` (`Exited`, `Stopped`, `Shutdown`), read by the announcing cleanup from a shutdown
  flag `kill_all` sets before cancelling; `stop_session_unheld` stops a session's watchers, and its
  mark in the watcher registry refuses a watcher for the clients the stop cancels and skips their
  settling hold.
- `tddy-session-lifecycle`: `agent_run_records::record_agent_runs` writes the record from the
  manager's announcements, next to `forward_agent_ends` in the daemon's mount; the startup re-attach
  and the close's `stop_what_holds_the_worktree` (through `stop_session_unheld`) read it.
- `tddy-agent-launch`: the lazy re-attach skips a session recorded ended (`its agent is recorded as
  ended`) or carrying `worktree-removed` (`it was closed`) without probing; a session with no record
  re-attaches exactly as before the record existed.
- `tddy-daemon`: starts the forwarder beside `forward_agent_ends`.

Sandboxed and `tool` sessions record no run; their holders are not the terminal manager. The rest of
the 2026-12-07 investigation (`2026-12-07-unreachable-coder-sessions-listed-active-after-restart`) —
unreachable is not live — is `#live-truth` 3/5's, which claims the entry.

Per-package records: [tddy-changeset](../../../packages/tddy-changeset/docs/changesets/2026-12-08-agent-run-record.md) ·
[tddy-cli-sessions](../../../packages/tddy-cli-sessions/docs/changesets/2026-12-08-agent-run-record.md) ·
[tddy-session-lifecycle](../../../packages/tddy-session-lifecycle/docs/changesets/2026-12-08-agent-run-record.md) ·
[tddy-agent-launch](../../../packages/tddy-agent-launch/docs/changesets/2026-12-08-agent-run-record.md) ·
[tddy-daemon](../../../packages/tddy-daemon/docs/changesets/2026-12-08-agent-run-record.md).
