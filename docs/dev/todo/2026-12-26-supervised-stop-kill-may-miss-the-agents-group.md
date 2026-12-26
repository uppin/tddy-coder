# 2026-12-26 — A supervised agent's stop may leave the rest of its process group running

**Category:** Future enhancement
**Source:** `2026-12-26-session-stop-waits-for-the-kill` (`kill_supervised_pid` in
`packages/tddy-agent-launch/src/supervised_signal.rs`)

A stop's SIGKILL of a supervised agent is `SignalSession`, which signals the agent's pid alone, followed by
`StopSession` for the group. `StopSession` sends the group SIGTERM and only SIGKILLs it after the supervisor's
`shutdown_grace_secs`; and it signals nothing when the supervisor has already reaped the agent. A descendant that
ignores SIGTERM therefore outlives the stop for that grace, or indefinitely. The stop now says so (its log names the
group still running), but does not end it. Found by reading the code; not reproduced against a real supervisor.

**Why deferred:** it needs a change to what `tddy-supervisor` offers (a SIGKILL of a session's group), which is a
privileged surface and a change of its own.

**Done when:** a stop's kill of a supervised agent SIGKILLs its process group, whether or not the agent has already
been reaped.
