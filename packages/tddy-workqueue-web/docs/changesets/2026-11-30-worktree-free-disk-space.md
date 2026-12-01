# 2026-11-30 — Queue rows show their worktree's size and free space

**Type:** Feature

Each planned-PR row shows its item's worktree as the daemon last measured it — `<size> · <free>
free` (`work-item-worktree-disk-<item id>`, `data-disk-bytes`, `data-free-bytes`), beside the commit
counts. `WorkItemWorktreeDiskContext` mirrors `WorkItemCommitCountsContext`;
`WorkQueueView` feeds it by joining the project's worktree-stats stream (`useWorkQueueWorktreeDisk`,
the stream the Worktrees screen reads) to each item's session worktree path. A worktree whose free
space is below 25 GiB is marked low (`data-low`, amber); free space that could not be measured is
omitted, and an item whose worktree was never measured shows nothing.

Full record: [`docs/dev/changesets/2026-11-30-worktree-free-disk-space.md`](../../../../docs/dev/changesets/2026-11-30-worktree-free-disk-space.md).
