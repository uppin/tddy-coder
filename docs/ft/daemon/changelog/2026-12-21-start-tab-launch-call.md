# 2026-12-21 — The agent launch call on a target is a recorded remote call

A start on a target streams the interactive call that starts its agent like every other remote
call: told as started when the call is built, then settled with the new outcome `attached` once
the agent is judged started (the call keeps running as the agent's terminal), `exited` with the
agent's exit code when it died in its startup window, or `unreachable` when the client could not
be spawned. It appears in `remote_calls` (as `"attached"`, with no exit code) and in
`in_flight_remote_calls` while the agent starts, so a start that overruns its deadline during the
launch names it. Recorded commands never carry a secret variable's value: assignments whose name
names a secret (containing `TOKEN`, `SECRET`, `PASSWORD` or `PASSPHRASE`, or ending in `KEY`)
keep the name and mask the value.

Implemented state: [session-agent-roster.md](../session-agent-roster.md),
[project-concept.md](../project-concept.md). Cross-package record:
[2026-12-21-start-tab-launch-call.md](../../../dev/changesets/2026-12-21-start-tab-launch-call.md).
