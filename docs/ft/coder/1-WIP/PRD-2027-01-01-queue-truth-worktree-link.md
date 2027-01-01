# Worktree size and cleanup state on the work item - PRD

**Date**: 2027-01-01
**PRD Type**: Enhancement
**Streak:** `#queue-truth` n10/12

## Affected Features

- **Primary Feature**: [PR stacking / work queue](../pr-stacking.md) — items show worktree size and cleanup state


## Summary

An item records the worktree its session works in — host, path, size on disk, when measured — and its cleanup state (`in-use`, `dirty`, `unpushed`, `clean-and-pushed`, `removed`), synced through n1's door from the worktree service on session end, on the item's branch push and on a slow timer. The view shows size and state; the orchestrator reads which worktrees it may clean.

## Background

Disk is the usual bottleneck; the orchestrator tracked worktrees by hand.

## Proposed Changes

### What's Changing

- Each item shows its worktree's size and whether it can be removed.

### What's Staying the Same

- Worktree tools.

## Impact Analysis

### Technical Impact

- New source + model.

### User Impact

- Cleanup decisions from the queue view.

## Implementation Plan

One pull request, `feature/queue-truth/worktree-link` — see the changeset
[`2027-01-01-queue-truth-worktree-link.md`](../../../dev/1-WIP/2027-01-01-queue-truth-worktree-link.md).

## Acceptance Criteria

- [ ] Size and state recorded and updated; cleanable only when clean and pushed.

## Decisions

- No cleanup action here.

## References

- [`docs/ft/coder/pr-stacking.md`](../pr-stacking.md)
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../../packages/tddy-session-activity/docs/session-notifications.md)
