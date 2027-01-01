# Item state from a Coder target, and a stalled event feed made visible - PRD

**Date**: 2027-01-01
**PRD Type**: Enhancement
**Streak:** `#queue-truth` n5/12

## Affected Features

- **Primary Feature**: [PR stacking / work queue](../pr-stacking.md) — a Coder-target session's item state reaches its queue without the hook-log follower
- **Related**: [Remote shell remote hooks PRD](../../daemon/1-WIP/PRD-2026-11-15-remote-shell-remote-hooks.md)

## Summary

A Coder target runs no daemon: its hooks and `tddy-tools send` append to `.tddy/hooks.log`, which the daemon holding the session reads through one long-lived stream over `coder ssh` — the stream that stalled on 2027-01-01. This node gives item state a path that does not depend on that stream: the target side keeps a **state file** (`.tddy/item-state.json`, rewritten whole and atomically, latest state wins), and the holding daemon reads it with **short, independent, time-bounded reads** through the session's remote shell (every 15 s and on every follower line), applying what changed through n1's door (and n4's route when the queue is on another daemon). The same read measures `hooks.log` against the follower's offset: a follower behind for more than 60 s, or reads failing for more than 2 minutes, set a `session.events` danger signal on the item — *events stalled since HH:MM* — and announce it to the operator, so a silent stall is no longer silent.

## Background

On 2027-01-01 a hook-log follower for a Coder target stalled silently and nine hours of events were lost.

## Proposed Changes

### What's Changing

- Item state written on a target reaches its item by reads independent of the follower.
- A stalled follower shows on the item and is announced.

### What's Staying the Same

- Hooks and the follower for lifecycle.

## Impact Analysis

### Technical Impact

- State file format, reconciler, staleness rule.

### User Impact

- No silent gap on a Coder target.

## Implementation Plan

One pull request, `feature/queue-truth/target-sync` — see the changeset
[`2027-01-01-queue-truth-target-sync.md`](../../../dev/1-WIP/2027-01-01-queue-truth-target-sync.md).

## Acceptance Criteria

- [ ] State file changes reach the item within one read period.
- [ ] A follower behind for over 60 s shows `events stalled` and is announced; recovery too.

## Decisions

- State file + independent reads.

## References

- [`docs/ft/coder/pr-stacking.md`](../pr-stacking.md)
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../../packages/tddy-session-activity/docs/session-notifications.md)
