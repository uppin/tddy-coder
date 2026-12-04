# Roster hosts emit watchable `host` activities - PRD

**Date**: 2026-12-04
**PRD Type**: Enhancement
**Streak**: `#host-roster` 8/10 (`feature/host-roster/host-activities`)

## Affected Features

- [docs/ft/daemon/project-concept.md](../project-concept.md) — § Watching sessions (watch kinds)

## Summary

A new watch kind **`host`**. The roster owner's session receives one activity per change of a host on
its roster:

| Event | When |
|---|---|
| `shutdown_scheduled` | a deadline appears where there was none, or moves earlier |
| `shutdown_extended` | the deadline moves later |
| `shutdown_cancelled` | the deadline disappears while the host keeps running |
| `added_manually` | the user adds the host to the roster |
| `started` / `stopped` | the power state reaches running / stopped |
| `unreachable` | the host stops answering (with the reason); `reachable` again when it answers |
| `lifecycle_task_finished` / `lifecycle_task_failed` | a start/stop task of the host ends (with task id, exit code) |

Detection is from the roster poller's successive views (so a change made in Coder's own UI is seen
too) and from lifecycle-task outcomes. Text forms read like `host mantasi/devbox (coder) shutdown
extended to 18:30 (was 17:30)`. A watch with `kinds: ["host"]` receives them; `WaitSessionWatchEvents`
surfaces them; an idle orchestrator is woken by them.

## Background

#1089 added `codebase_connection` for split sessions' codebase hosts; nothing reports lifecycle or
schedule changes of hosts.

## Proposed Changes

### What's Changing

`SessionNotificationSource::Host` + `WatchKind::Host` and every place a kind is listed (#1089 pattern);
a `host_activity` module in `tddy-session-activity` (event type, text, the diff of two roster views
with an unreachable debounce); the producer wired to n4's poller and roster add, publishing on the
`SessionNotificationBus` for the roster's owner.

### What's Staying the Same

`codebase_connection` events; existing kinds.

## Impact Analysis

### Technical Impact

`tddy-daemon-kernel`, `tddy-session-activity`, `tddy-host-roster` (hook), `tddy-tool-engine`
(`WATCH_KINDS`), `tddy-tools` (monitor help), `tddy-automations` (limits), `tddy-telegram-control`
(skip arm), daemon wiring.

### User Impact

Orchestrators react to host changes without polling.

## Implementation Plan

One PR.

## Acceptance Criteria

- [ ] A deadline moving later emits one `shutdown_extended` with old and new times.
- [ ] A deadline appearing / disappearing emits `shutdown_scheduled` / `shutdown_cancelled`.
- [ ] Power reaching running / stopped emits `started` / `stopped` once.
- [ ] A host failing its probe for longer than the debounce emits one `unreachable` with the reason.
- [ ] A manual add emits `added_manually`; an automatic entry appearing does not.
- [ ] A lifecycle task ending emits `lifecycle_task_finished` / `_failed` with the task id.
- [ ] A watch on `host` receives them; a watch on other kinds does not.

## References

- `docs/dev/1-WIP/2026-12-04-host-roster-host-activities.md` (changeset)
- #1089 (`codebase_connection`) — the pattern reused
