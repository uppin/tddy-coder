# Usage-limit stops on the work item - PRD

**Date**: 2027-01-01
**PRD Type**: Enhancement
**Streak:** `#queue-truth` n8/12

## Affected Features

- **Primary Feature**: [PR stacking / work queue](../pr-stacking.md) — a usage-limited session is marked on its item


## Summary

On 2027-01-01 a worker sat stopped by a usage limit for three hours and nothing said so. This node detects the stop for Claude Code sessions, reports it as a new activity status `UsageLimited` (with the reset time when the agent gives one), and maps it onto the item's `session.lifecycle` as *stopped by a usage limit — resets HH:MM* (danger), which wakes the queue owner through n1's door.

## Background

2027-01-01: three silent hours on a usage limit.

## Proposed Changes

### What's Changing

- The item says the session is stopped by a usage limit and when it resets.

### What's Staying the Same

- Other lifecycle signals.

## Impact Analysis

### Technical Impact

- Hook classification + status.

### User Impact

- Operator and orchestrator see the stop at once.

## Implementation Plan

One pull request, `feature/queue-truth/usage-limit` — see the changeset
[`2027-01-01-queue-truth-usage-limit.md`](../../../dev/1-WIP/2027-01-01-queue-truth-usage-limit.md).

## Acceptance Criteria

- [x] A usage-limited Claude Code stop shows on the item within one hook report and wakes the owner.

## Decisions

- Claude Code first.

## References

- [`docs/ft/coder/pr-stacking.md`](../pr-stacking.md)
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../../packages/tddy-session-activity/docs/session-notifications.md)
