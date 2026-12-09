# 2026-12-09 — A supervisor-brokered agent is not captured before it is killed

**Category:** Future enhancement
**Source:** `docs/dev/1-WIP/2026-12-09-hard-stop-terminate-task.md` (`#hard-stop` 1/5, PR
[#1189](https://github.com/uppin/tddy-coder/pull/1189)) and its capture step in `#hard-stop` 2/5
(PR [#1192](https://github.com/uppin/tddy-coder/pull/1192)).

A `terminate_session` task captures an agent still running when its grace runs out, before the
SIGKILL. It does this with the OS's tools run by the daemon (`sample`, `footprint`, `vmmap`, or
`/proc`). A tool session's child that the **supervisor** brokers runs as another OS user, in a cgroup
the supervisor owns. The daemon reaches it only through the supervisor's `signal_session` and
`stop_session` RPCs: the termination task signals it through that holder, never by pid. The
daemon's capture tools lack the rights to read it: `sample` needs `task_for_pid`, and
`/proc/<pid>/stack` needs privileges. The capture of such a child records each tool as failed, and
the kill goes ahead.

**Why deferred.** Getting a capture of one would mean the supervisor running the capture as root
and handing the files back. That is a new supervisor RPC, and the supervisor knows no agent
specifics (`supervisor-knows-no-agent-specifics`), so the capture tool list would travel in the
request. None of the 2026-12-06 frozen agents were brokered.

**What remains.**
- A supervisor RPC that captures a brokered session's process (root deep, tree shallow, bounded) into a directory the daemon names.
- The termination task's capture step calling it for a `ProcessTab` target.
- `summary.json` naming the supervisor as the capturer.
