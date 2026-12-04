# A session keeps a hosts roster with live state and free disk - PRD

**Date**: 2026-12-04
**PRD Type**: Enhancement
**Streak**: `#host-roster` 4/10 (`feature/host-roster/host-roster`)

## Affected Features

- [docs/ft/daemon/project-concept.md](../project-concept.md) — sessions, orchestrators, children
- [docs/ft/coder/pr-stacking.md](../../coder/pr-stacking.md) — work items (their sessions' hosts feed the roster)
- [docs/ft/web/hosts-screen.md](../../web/hosts-screen.md) — host ids and kinds reused

## Summary

Every session has a **Hosts roster**: the hosts it works with. Entries come from two origins:
- **automatic** — the session's own host, the hosts of sessions it spawned (`orchestrator_session_id`)
  and the hosts of sessions bound to its work-queue items (daemon host, or the SSH / Coder target a
  session runs on); computed live, never stale;
- **manual** — hosts the user adds (any known daemon host or derived host id).

**Any** entry can be removed. A removed automatic entry **never** returns on its own — only a manual
add restores it. Each entry shows live state: reachable or not (with the reason), the lifecycle power
state and scheduled shutdown (n3), the running lifecycle task if any, and the host's **free disk**
(free / total / low, with the time it was measured).

## Background

There is no per-session host list. Disk is reported per work item (#1088) and only for worktrees on
the queue's host; the operator asked for host free disk on the host's roster entry instead.

## Proposed Changes

### What's Changing

- A `tddy-host-roster` crate: the roster record (`host-roster.yaml` in the session dir: manual
  entries + removed ids, single writer), auto-entry derivation from ports (own host, children, queue
  items), and a poller that builds live entries: lifecycle state through n3's resolver, running task
  by `host` label (n1), free disk (daemon host: local `df`; SSH / Coder host while running: `df -Pk`
  of the home over its remote shell, at most every 5 min — its failure is the host's
  unreachable reason). Refresh: 30 s for hosts on at least one roster, 5 s while a lifecycle task
  runs, immediately after an add/remove/lifecycle op.
- `HostService`: `ListHostRoster`, `WatchHostRoster` (snapshot + updates), `AddRosterHost`,
  `RemoveRosterHost`, served by the daemon holding the session; only the session's owner may change it.

### What's Staying the Same

`worktree_disk` on `work_queue_status` and the work item row (they move out in n9 / n10); the Hosts
screen; known-hosts and derived-host listings.

## Impact Analysis

### Technical Impact

New crate `tddy-host-roster`; `tddy-service` (`host.proto`); adapters for the session catalog and the
work queue in `tddy-session-lifecycle` / `tddy-daemon-rpc`; daemon wiring. Remote `df` costs one
remote call per host per 5 min while running.

### User Impact

None in the UI yet (n10).

## Implementation Plan

One PR: crate + record + derivation + poller + 4 RPCs + adapters + wiring.

## Acceptance Criteria

- [ ] A session's roster lists its own host and the host of each spawned child and queue-item
      session, each once, with the sessions it came from.
- [ ] A manually added host is listed as manual and survives a daemon restart.
- [ ] Removing an automatic entry hides it, and it stays hidden when another child lands on that
      host; adding it manually brings it back.
- [ ] An entry shows the lifecycle state, scheduled shutdown and running lifecycle task of its host.
- [ ] A running SSH/Coder host shows free / total / low disk measured over its remote shell; a failed
      probe marks it unreachable with the reason; a stopped host keeps its last disk value and age.
- [ ] Adding an unknown host id is refused naming it.

## References

- `docs/dev/1-WIP/2026-12-04-host-roster-host-roster.md` (changeset)
