# A Coder host's scheduled shutdown can be set, extended and cancelled - PRD

**Date**: 2026-12-04
**PRD Type**: Enhancement
**Streak**: `#host-roster` 7/10 (`feature/host-roster/coder-schedule`)

## Affected Features

- docs/ft/daemon host lifecycle (n3's PRD until wrapped) — scheduled-shutdown operations

## Summary

A Coder workspace host advertises and serves the three **scheduled shutdown** operations:

| Operation | Coder REST |
|---|---|
| **set** `at` | `PUT /api/v2/workspaces/{id}/ttl {ttl_ms}` (auto-stop on) then `PUT /api/v2/workspaces/{id}/extend {deadline: at}` |
| **extend** `by` | `PUT /api/v2/workspaces/{id}/extend {deadline: current deadline + by}` |
| **cancel** | `PUT /api/v2/workspaces/{id}/ttl {ttl_ms: null}` (no auto-stop) |

Each is refused with a reason when it cannot apply — the workspace is not running, there is no
deadline to extend, Coder refuses the deadline (e.g. beyond the template's max deadline: Coder's own
words are returned). After every operation the host's state is re-read, so what is reported is what
Coder now says, not what was asked for.

## Background

n3 reads `deadline` and `ttl_ms` but every schedule operation refuses as unsupported. The workspace UUID
the endpoints need is read from the same workspace lookup.

## Proposed Changes

### What's Changing

- Coder provider implements `set_shutdown`, `extend_shutdown`, `cancel_shutdown`; its capabilities
  advertise them.
- `HostService`: `SetHostShutdown {host_id, at_unix_ms}`, `ExtendHostShutdown {host_id, by_ms}`,
  `CancelHostShutdown {host_id}`, each answering the host's lifecycle state after the change; routed
  to the parent daemon.

### What's Staying the Same

Start/stop; SSH, daemon and VM hosts keep refusing schedule operations.

## Impact Analysis

### Technical Impact

`tddy-host-service`, `tddy-service` (`host.proto`). Whether `PUT /ttl` also moves the running build's
deadline differs between Coder versions — unverified against a real deployment
(`docs/dev/todo/2026-11-16-coder-hosts-never-run-against-a-real-deployment.md`); the re-read is what
keeps the reported state honest either way.

### User Impact

None in the UI until n10; agents in n9.

## Implementation Plan

One PR.

## Acceptance Criteria

- [ ] `ExtendHostShutdown{by: 1h}` on a running workspace with a deadline moves it 1 h later and
      answers the new deadline.
- [ ] `SetHostShutdown{at}` on a workspace with manual shutdown turns auto-stop on and answers `at`.
- [ ] `CancelHostShutdown` turns auto-stop off; the answer has no deadline if Coder reports none.
- [ ] Each on a stopped workspace is refused: "the workspace is not running".
- [ ] A Coder refusal (400) is returned with Coder's message.
- [ ] `GetHostLifecycle` for a Coder host advertises the three operations.

## References

- `docs/dev/1-WIP/2026-12-04-host-roster-coder-schedule.md` (changeset)
