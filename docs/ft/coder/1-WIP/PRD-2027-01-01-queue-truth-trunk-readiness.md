# Trunk health and base freshness as work-item readiness - PRD

**Date**: 2027-01-01
**PRD Type**: Enhancement
**Streak:** `#queue-truth` n12/12

## Affected Features

- **Primary Feature**: [PR stacking / work queue](../pr-stacking.md) — master red and base freshness in item readiness


## Summary

The queue keeps its trunk's state — tip, checks at the tip (green / red / running), red since — from the GitHub inbox (`branch_commits`, `checks_at(tip)`), and each item's freshness against it (behind by N, predicted conflict). Master red adds a `trunk.red` hold (n6's holds surface) to every item with an open PR and a `trunk` condition to armed merges; a trunk commit re-evaluates freshness and marks items that need a propagate. Each change is a `work_queue` activity.

## Background

Master's health was checked by hand before landing.

## Proposed Changes

### What's Changing

- A red master holds merges and says so; items show how far behind trunk they are.

### What's Staying the Same

- Trunk watch for homes.

## Impact Analysis

### Technical Impact

- Trunk source, hold, condition.

### User Impact

- No landing onto a red master.

## Implementation Plan

One pull request, `feature/queue-truth/trunk-readiness` — see the changeset
[`2027-01-01-queue-truth-trunk-readiness.md`](../../../dev/1-WIP/2027-01-01-queue-truth-trunk-readiness.md).

## Acceptance Criteria

- [ ] Red holds and announces; green releases; behind counts shown; armed merges wait.

## Decisions

- Holds on open PRs only.

## References

- [`docs/ft/coder/pr-stacking.md`](../pr-stacking.md)
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../../packages/tddy-session-activity/docs/session-notifications.md)
