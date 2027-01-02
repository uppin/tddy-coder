# 2027-01-02 — An item's pull request shows on it, and its changes are item changes

The pull request a work item carries now shows on the item — state, checks (with the failing names), review
decision and mergeability — and each change is announced as an item change, heard by the queue's owner with
every other one. A merged PR marks its item merged, so its dependents become ready. The queue follows a PR from
the moment it is assigned, reacts to GitHub's announcements as they arrive rather than polling, stops when the PR
is unassigned, and picks up again after a daemon restart. The owner no longer gets a separate `github_pr` record
for a queue item's PR. See
[pr-stacking.md § PR state on the item](../pr-stacking.md#pr-state-on-the-item-added-2027-01-02-queue-truth-712).
