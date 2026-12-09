# A session stop ends an agent that ignores SIGTERM — PRD

**Date**: 2026-12-09
**PRD Type**: Bug fix / Enhancement
**Status**: 🚧 In Progress
**Streak**: `#hard-stop` 1/5

## Affected Features

- [Long-running background tasks](../background-tasks.md): a new task kind, `terminate_session`.
- Session stop: the web **Terminate** button, `SignalSession`, the project-home `TerminateSession` tool, **Close**, **Delete**, and project delete.
- Daemon configuration: a new `session_stop` block.

## Summary

Stopping a session ends its agent even when the agent no longer responds. The daemon sends SIGTERM and waits a grace period (default **30 s**, `session_stop.grace_secs`). If the agent is still running, the daemon SIGKILLs it, together with its process group when the agent leads one.

Each stop runs as a **termination task**, kind `terminate_session`. The task is kept for 24 h, its log records every step, and it appears in the Tasks page and in `ListTasks`. The stop answers only once the agent is gone, with the task id and how the agent ended. Cancelling a termination task kills the agent at once.

## Background

On 2026-12-06 a cursor-agent froze with its event loop stuck. Three SIGTERMs over 2 m 47 s did nothing, and the operator killed it from Activity Monitor. Today:

- Terminate sends one SIGTERM and never follows up.
- Close and Delete kill the agent instantly, giving a healthy agent no time to shut down cleanly.
- Nothing kills an agent's children.

## Proposed Changes

### What's Changing

| Stop | Today | After |
|---|---|---|
| Terminate (web), `SignalSession` SIGTERM, `TerminateSession` tool | one SIGTERM, answer at once | termination task; answer when the agent is gone |
| `SignalSession` SIGKILL | one SIGKILL | termination task with no grace |
| Close | SIGTERM, then the PTY task's back-to-back TERM+KILL | termination task, then the tabs |
| Delete | 5 s grace for tmux runs; instant KILL for a PTY main | termination task before anything else is stopped |
| Project delete | one SIGTERM | termination task |
| Local tmux-run end | 5 s grace | the configured grace |

- `SignalSessionResponse` gains `task_id` and `outcome` (`EXITED_ON_SIGTERM`, `KILLED_AFTER_GRACE`, `KILLED_ON_CANCEL`, `ALREADY_GONE`).
- The Terminate button shows **Terminating…** until the stop answers.
- A direct Coder/ssh run that the daemon stops is logged as stopped, not as a failure with exit code 1.

### What's Staying the Same

- SIGINT is a single signal.
- Remote tmux sessions are detached, not terminated.
- Daemon shutdown and Desktop quit (`#hard-stop` 3/5 and 5/5).
- Diagnostics are not captured yet (`#hard-stop` 2/5).

## Impact Analysis

### Technical Impact

- A stop of a frozen agent now takes up to the grace before it answers. A `SignalSession` forwarded to another daemon is given a deadline of the grace plus slack.
- A proto change (two response fields and an enum). Older clients ignore the new fields.

### User Impact

- A frozen agent is gone within about 30 s of Terminate, without Activity Monitor.
- Every stop has a log the operator can read in Tasks.

## Implementation Plan

See the changeset `docs/dev/1-WIP/2026-12-09-hard-stop-terminate-task.md`.

## Acceptance Criteria

- [ ] An agent that ignores SIGTERM is killed once the grace has passed. The stop answers `KILLED_AFTER_GRACE` only after it is gone.
- [ ] An agent that exits on SIGTERM answers `EXITED_ON_SIGTERM` as soon as it has exited.
- [ ] Processes in the agent's own process group are killed with it.
- [ ] Every stop appears as a `terminate_session` task, kept for 24 h, whose log names each step.
- [ ] Cancelling a termination task kills the agent at once.
- [ ] Close, Delete, project delete and the `TerminateSession` tool behave the same way.
- [ ] `session_stop.grace_secs` defaults to 30 and can be changed in daemon YAML.
- [ ] A pid reused by another process is never signalled.
- [ ] A stopped direct Coder/ssh run is logged as stopped.
- [ ] The Terminate button reads **Terminating…** until the stop answers.

## References

### Affected Features (Complete List)

- `docs/ft/daemon/background-tasks.md`
- Session stop (web drawer, daemon session RPCs, project-home tools)

### Related Documentation

- 2026-12-06 post-mortem and review, PR #1167
