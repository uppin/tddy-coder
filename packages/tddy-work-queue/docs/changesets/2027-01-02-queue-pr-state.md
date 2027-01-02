# 2027-01-02 — The queue's PR sync: a PR's state on its item

**Type:** Feature

`#queue-truth` 7/12. `state_sync::QueuePrSync` (snapshot → `pr.*` signals through the door, `pr_status` merged,
follows assignment, ignores a PR no item carries), `rules::pr_changes` (`pr_signals`, `assigned_prs`,
`repo_of_pr_url`) and the `PrSnapshots`, `QueuePrAssignments` and `QueuePrSyncs` ports. See
[architecture.md](../architecture.md).
