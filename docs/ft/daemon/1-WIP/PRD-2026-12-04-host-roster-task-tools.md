# Orchestrator task tools: list, read, wait for, cancel and grep tasks - PRD

**Date**: 2026-12-04
**PRD Type**: Enhancement
**Streak**: `#host-roster` 5/10 (`feature/host-roster/task-tools`)

## Affected Features

- [docs/ft/daemon/project-concept.md](../project-concept.md) — orchestrator tools
- [docs/ft/daemon/background-tasks.md](../background-tasks.md) — task model

## Summary

An orchestrator (and any project-home session) gets generic task tools:

| Tool | Does |
|---|---|
| `ListTasks` | tasks it may see, filtered by kind, host, session, state |
| `ReadTaskOutput` | a task's state + log lines: `tail` or `from_offset` + `limit`, with the next offset |
| `WaitForTask` | blocks until the task ends or `timeout_ms`; returns the end state and the last lines |
| `CancelTask` | cancels a task it may see |
| `GrepTaskOutput` | regex, context lines, bounded matches, says when truncated |

**Scope:** a session sees tasks it started, tasks of its child sessions, and lifecycle tasks of hosts
on its roster (n4). A task on another daemon is reached with `daemon_instance_id`.

## Background

The only task-touching exec tools are `Shell` (background) and `Await` (unscoped, returns the whole
ring). Host start/stop (n3) return task ids that an agent must be able to follow.

## Proposed Changes

### What's Changing

A `task_tools` family in `tddy-tool-engine` (names, schemas, argument parsing, rendering), port
methods on `ProjectHomePort`, the daemon port implementation in `tddy-daemon-rpc` holding the
`TaskRegistry` and the scope check, cross-host forwarding, registration in the catalogue, read-only
list, admission and the agent prompt.

### What's Staying the Same

`Await` and `Shell`; `TaskService` for the web.

## Impact Analysis

### Technical Impact

`tddy-tool-engine`, `tddy-daemon-rpc`, `tddy-tools` (admission), `tddy-agent-launch` (prompt).

### User Impact

Agents can follow host operations and any long task without the web.

## Implementation Plan

One PR.

## Acceptance Criteria

- [ ] `ListTasks` returns the caller's own and its children's tasks and a roster host's lifecycle
      task, and not an unrelated session's task.
- [ ] `ReadTaskOutput{tail: 20}` returns the last 20 lines and `next_offset`; `from_offset` pages on.
- [ ] `WaitForTask` returns when the task ends with its status, exit code and last lines; on timeout
      it returns "still running" with the current offset.
- [ ] `CancelTask` on a task outside the scope is refused naming the task.
- [ ] `GrepTaskOutput` returns matches with context and `truncated` past `max_matches`.
- [ ] Each tool reaches a task on another daemon with `daemon_instance_id`.

## References

- `docs/dev/1-WIP/2026-12-04-host-roster-task-tools.md` (changeset)
