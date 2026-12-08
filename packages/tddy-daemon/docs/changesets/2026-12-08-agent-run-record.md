# 2026-12-08 — The daemon starts the agent-run-record forwarder

**Type:** Fix · `#live-truth` 1/5, PR [#1180](https://github.com/uppin/tddy-coder/pull/1180)

`runtime/mount_host.rs`: `record_agent_runs` starts
`tddy_session_lifecycle::agent_run_records::record_agent_runs` on the CLI manager's `agent_starts()`
and `agent_ends()` channels with the mount's sessions-base resolver and the daemon's OS user, next to
`forward_agent_ends` in `mount_session_services`. Wiring only; the behaviour is the library's. Full
record:
[`docs/dev/changesets/2026-12-08-agent-run-record.md`](../../../docs/dev/changesets/2026-12-08-agent-run-record.md).
