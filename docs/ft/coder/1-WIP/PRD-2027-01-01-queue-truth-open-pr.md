# Opening a pull request through the work queue - PRD

**Date**: 2027-01-01
**PRD Type**: Enhancement
**Streak:** `#queue-truth` n3/12

## Affected Features

- **Primary Feature**: [PR stacking / work queue](../pr-stacking.md) — a queue tool opens the item's PR and assigns it


## Summary

A new owner tool `work_item_open_pr { item_id, base?, title?, body?, draft }` opens the item's pull request as the project's GitHub account from the item's branch (its line parent's branch, else the trunk, as base; the item's title and description by default) and assigns it to the item in the same call, so the queue knows every PR the streak opens. Reading stays through the queue (`work_pr_read`, `work_queue_status`).

## Background

PRs were opened with `gh pr create` and assigned by hand afterwards; the queue learned of them only when someone remembered.

## Proposed Changes

### What's Changing

- `work_item_open_pr` opens and assigns in one call.

### What's Staying the Same

- Assignment, reading through the queue, the PR watch.

## Impact Analysis

### Technical Impact

- A new owner tool and queue op.

### User Impact

- Every PR of a streak is on its item from the moment it exists.

## Implementation Plan

One pull request, `feature/queue-truth/open-pr` — see the changeset
[`2027-01-01-queue-truth-open-pr.md`](../../../dev/1-WIP/2027-01-01-queue-truth-open-pr.md).

## Acceptance Criteria

- [ ] Opening assigns.
- [ ] Base defaults to the line parent's branch or the trunk.
- [ ] Refusals write nothing on GitHub.

## Decisions

- Owner-only tool.

## References

- [`docs/ft/coder/pr-stacking.md`](../pr-stacking.md)
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../../packages/tddy-session-activity/docs/session-notifications.md)
