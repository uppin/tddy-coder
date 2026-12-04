# Orchestrator host tools: list, add, remove, start, stop and reschedule roster hosts - PRD

**Date**: 2026-12-04
**PRD Type**: Enhancement
**Streak**: `#host-roster` 9/10 (`feature/host-roster/host-tools`)

## Affected Features

- [docs/ft/daemon/project-concept.md](../project-concept.md) — orchestrator tools
- [docs/ft/coder/pr-stacking.md](../../coder/pr-stacking.md) — `work_queue_status` loses `worktree_disk`

## Summary

| Tool | Does |
|---|---|
| `ListHosts` | the caller's roster: each host's id, label, kind, origin, reachability, power state, scheduled shutdown, advertised operations, running lifecycle task, free disk |
| `AddHost` / `RemoveHost` | change the caller's roster (any entry can be removed) |
| `StartHost` / `StopHost` | start/stop a roster host; returns the task id + its daemon for the task tools |
| `ScheduleHostShutdown` | `{host_id, at_unix_ms}` set / `{host_id, extend_by_ms}` extend / `{host_id, cancel: true}` cancel |

An operation the host does not advertise is refused with the reason ("mantasi/devbox (coder) cannot
… : …", "SSH hosts have no lifecycle"). `work_queue_status` no longer carries `worktree_disk`: host
free disk is read from `ListHosts`.

## Background

n3, n4 and n7 serve these over RPC; agents have no tool for them.

## Proposed Changes

### What's Changing

A `host_tools` family in `tddy-tool-engine`, `ProjectHomePort` methods, the daemon port in
`tddy-daemon-rpc` over the roster and the lifecycle RPCs (cross-host via the host's parent), catalogue
/ read-only / admission / prompt registration; removal of `worktree_disk` from `work_queue_status`
(`worktree_disk.rs`, `queue_legs.rs`) and its tool description.

### What's Staying the Same

The Hosts screen; the web work item disk (removed in n10).

## Impact Analysis

### Technical Impact

`tddy-tool-engine`, `tddy-daemon-rpc`, `tddy-tools`, `tddy-agent-launch` (prompt).

### User Impact

An orchestrator can keep its hosts up while work runs and shut them down after.

## Implementation Plan

One PR.

## Acceptance Criteria

- [ ] `ListHosts` returns the roster with state, schedule, operations and disk per host.
- [ ] `AddHost` adds a known host; an unknown id is refused naming it; `RemoveHost` removes any entry.
- [ ] `StartHost` on a Coder host returns a task id readable with `ReadTaskOutput`.
- [ ] `StartHost` on an SSH host is refused with the reason; `ScheduleHostShutdown` on a VM likewise.
- [ ] `ScheduleHostShutdown{extend_by_ms}` answers the new deadline.
- [ ] A host that is not on the caller's roster is refused: "not on this session's hosts roster".
- [ ] `work_queue_status` nodes carry no `worktree_disk`.

## References

- `docs/dev/1-WIP/2026-12-04-host-roster-host-tools.md` (changeset)
