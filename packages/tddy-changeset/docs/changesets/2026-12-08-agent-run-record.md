# 2026-12-08 — The agent-run record module

**Type:** Fix · `#live-truth` 1/5, PR [#1180](https://github.com/uppin/tddy-coder/pull/1180)

`agent_run_record.rs`: the durable record of a session's agent run, the file `agent-run` in the
session directory — `AgentRun` (`Running { since }`, `Ended { at, outcome }`),
`record_agent_running_on`, `record_agent_ended_on` (which stamps `.session.yaml` `updated_at` only
from a `running` record) and `agent_run_on` (`None` for a session with no record), over the
filesystem port. A file beside `.session.yaml` rather than a field of it, for the reason
`worktree-removed` is: `SessionMetadata` is `deny_unknown_fields`, so a daemon that predates the
field could no longer read a session's record. Full record:
[`docs/dev/changesets/2026-12-08-agent-run-record.md`](../../../dev/changesets/2026-12-08-agent-run-record.md).
