# Pull-request changes as work-item changes - PRD

**Date**: 2027-01-01
**PRD Type**: Enhancement
**Streak:** `#queue-truth` n7/12

## Affected Features

- **Primary Feature**: [PR stacking / work queue](../pr-stacking.md) — PR state, checks and review synced onto the item
- **Related**: [Session notifications](../../daemon/session-notifications.md) — `github_pr` no longer used for queue PRs

## Summary

The queue subscribes to the GitHub inbox for the PRs its items carry (subscription follows assignment) and syncs each PR's state — open/draft/merged/closed, checks (running/failed/passed with failing names), review decision, mergeability, head SHA — into `pr.*` signals and `WorkItem.pr_status` through n1's door. The orchestrator hears a `work_queue` activity per change instead of a separate `github_pr` record; the daemon stops subscribing queue owners to the `PrWatcher`.

## Background

PR changes reached the orchestrator as a separate feed, never in the queue it reads.

## Proposed Changes

### What's Changing

- A PR's checks, review and merge show on its item and are announced as item changes.

### What's Staying the Same

- The status stream in the view.

## Impact Analysis

### Technical Impact

- Queue-owned inbox subscription.

### User Impact

- One feed for the orchestrator.

## Implementation Plan

One pull request, `feature/queue-truth/pr-state` — see the changeset
[`2027-01-01-queue-truth-pr-state.md`](../../../dev/1-WIP/2027-01-01-queue-truth-pr-state.md).

## Acceptance Criteria

- [ ] Checks, review, mergeability and merge are item changes.
- [ ] No `github_pr` records for queue PRs.

## Decisions

- PrWatcher retired for queues only.

## References

- [`docs/ft/coder/pr-stacking.md`](../pr-stacking.md)
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../../packages/tddy-session-activity/docs/session-notifications.md)
