# Work item state across hosts without the notification relay - PRD

**Date**: 2027-01-01
**PRD Type**: Enhancement
**Streak:** `#queue-truth` n4/12

## Affected Features

- **Primary Feature**: [PR stacking / work queue](../pr-stacking.md) — a session's item state reaches a queue on another host by a direct, retried call
- **Related**: [Project concept § Watching sessions on other hosts](../../daemon/project-concept.md)

## Summary

n1's door writes only on the queue's own host. Here item state held by one daemon and owned by a queue on **another daemon** travels by a **direct call** to the queue's host (`WorkQueueSyncService.ApplyItemSignals`, a new proto service) — never through the notification relay or a hook-log follower. Writes wait in a durable outbox on the sending daemon, latest state per (item, key), and are retried with backoff until the queue's host acknowledges them; a route that keeps failing is announced to the operator, never dropped. (A Coder target, where no daemon runs, is n5 `target-sync`: it reaches the daemon holding the session first, and from there this route.)

## Background

On 2027-01-01 every remote→home event was lost for nine hours: a hook-log follower stalled silently. Queue state must not ride on a path that can stall without saying so.

## Proposed Changes

### What's Changing

- Item state from a remote session arrives or the operator is told it is not arriving.

### What's Staying the Same

- The relay, for the events it still carries.

## Impact Analysis

### Technical Impact

- New proto service, outbox, retry.

### User Impact

- No silent gaps in the queue view.

## Implementation Plan

One pull request, `feature/queue-truth/cross-host-sync` — see the changeset
[`2027-01-01-queue-truth-cross-host-sync.md`](../../../dev/1-WIP/2027-01-01-queue-truth-cross-host-sync.md).

## Acceptance Criteria

- [ ] Remote item state lands on the queue's host.
- [ ] An outage delays, never drops.
- [ ] A long outage is announced, and its end too.

## Decisions

- Direct call; latest state wins.

## References

- [`docs/ft/coder/pr-stacking.md`](../pr-stacking.md)
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../../packages/tddy-session-activity/docs/session-notifications.md)
