# Resource limits as work-item readiness - PRD

**Date**: 2027-01-01
**PRD Type**: Enhancement
**Streak:** `#queue-truth` n6/12

## Affected Features

- **Primary Feature**: [PR stacking / work queue](../pr-stacking.md) — items held by CI slot caps, lane caps, disk floors and host shutdown
- **Related**: [Hosts roster](../../daemon/hosts-roster.md) — host facts read

## Summary

Readiness today is only unmet `needs`. This node adds **holds**: queue-level limits (`WorkQueue.limits { ci_slots, lane_cap, disk_floor_bytes }`, set by the owner with `work_queue_set_limits`) and host facts (free disk, scheduled shutdown from the host roster) evaluated into `limits.*` signals through n1's door, and read by waves/readiness: an item whose needs are met but which a hold keeps back reads *held: <reason>*, the Start control warns with it, and each hold's arrival and release is a `work_queue` activity.

## Background

The orchestrator tracked caps and disk floors by hand (orchestrate-work § 8).

## Proposed Changes

### What's Changing

- The queue says why a ready item should not start yet.

### What's Staying the Same

- Needs and waves.

## Impact Analysis

### Technical Impact

- Queue limits, evaluator, signals.

### User Impact

- Operator sees held items and why.

## Implementation Plan

One pull request, `feature/queue-truth/readiness-limits` — see the changeset
[`2027-01-01-queue-truth-readiness-limits.md`](../../../dev/1-WIP/2027-01-01-queue-truth-readiness-limits.md).

## Acceptance Criteria

- [ ] Each hold kind shows with its reason and is announced on arrival and release.
- [ ] Holds never mask unmet needs.

## Decisions

- Readiness, not enforcement.

## References

- [`docs/ft/coder/pr-stacking.md`](../pr-stacking.md)
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../../packages/tddy-session-activity/docs/session-notifications.md)
