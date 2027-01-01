# Merging through the work queue with a chosen merge method - PRD

**Date**: 2027-01-01
**PRD Type**: Bug Fix
**Streak:** `#queue-truth` n2/12

## Affected Features

- **Primary Feature**: [PR stacking / work queue](../pr-stacking.md) — merge, land and armed merges take a merge method, squash by default
- **Related**: orchestration skills — workers arm a queue merge instead of running their own merge watchers

## Summary

`work_item_merge`, `work_queue_land` and a firing merge schedule all call `GithubPrApi::merge_pr(number)`, which hard-codes `{"merge_method":"merge"}` (`tddy-github/src/pr_api.rs:644`) — so on 2027-01-01 the queue made a merge commit where squash was wanted. This node threads a `MergeMethod { Squash, Merge, Rebase }` from the tool/RPC through `QueueGithub::merge` to the REST call, defaults it to `squash`, stores it on an armed merge schedule, and moves the agent docs so workers arm a queue merge instead of running their own `gh pr merge --auto` watchers.

## Background

On 2027-01-01 `work_item_merge` produced a merge commit where squash was wanted: the REST call hard-codes `merge`.

## Proposed Changes

### What's Changing

- Every queue merge squashes unless told otherwise.
- Arming a merge records the method; the armed merge fires with it.
- Workers stop merging on their own; the orchestrator arms the queue.

### What's Staying the Same

- Propagation, repoint and schedule conditions.
- `gh stack merge` for registered stacks (the queue refuses those with a reason).

## Impact Analysis

### Technical Impact

- A `MergeMethod` through the GitHub client, the queue engine, tools, RPCs and the schedule record.

### User Impact

- No more surprise merge commits on master.
- One place (the queue) where merges are armed and seen.

## Implementation Plan

One pull request, `feature/queue-truth/merge-method` — see the changeset
[`2027-01-01-queue-truth-merge-method.md`](../../../dev/1-WIP/2027-01-01-queue-truth-merge-method.md).

## Acceptance Criteria

- [ ] A queue merge with no method squashes.
- [ ] A named method is used as given.
- [ ] An armed merge fires with the method it was armed with.
- [ ] A registered-stack member is refused with a reason naming `gh stack merge`.

## Decisions

- Default squash; standalone PR.

## References

- [`docs/ft/coder/pr-stacking.md`](../pr-stacking.md)
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../../packages/tddy-session-activity/docs/session-notifications.md)
