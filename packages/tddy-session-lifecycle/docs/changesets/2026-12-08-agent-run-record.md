# 2026-12-08 — The run-record forwarder, the re-attach skip, and a close that stops without holding

**Type:** Fix · `#live-truth` 1/5, PR [#1180](https://github.com/uppin/tddy-coder/pull/1180)

`agent_run_records.rs`: `record_agent_runs(starts, ends, sessions_base_for, daemon_os_user)` writes
each announced main-agent start as `running` and each end but the shutdown's as `ended <outcome>` in
`<sessions base of its OS user>/sessions/<id>` — an end the daemon's own shutdown caused writes
nothing, so a session running when the daemon stopped still reads `running` to the next one. The
daemon starts it beside `forward_agent_ends`.

`svc_reattach_live_tmux_tabs.rs`: the startup re-attach leaves a session whose run record says ended
(`its agent is recorded as ended`) or that carries `worktree-removed` (`it was closed`) without
probing its target or starting a watcher; a session with no record re-attaches as before.

`svc_close_session/close_tabs.rs`: `stop_what_holds_the_worktree` stops the session through
`stop_session_unheld` — the close owns the session's fate, so the client it cancels is never handed
to a detach watcher. Full record:
[`docs/dev/changesets/2026-12-08-agent-run-record.md`](../../../dev/changesets/2026-12-08-agent-run-record.md).
