# 2026-11-30 — The Worktree tab shows the free space of the filesystem holding the worktree

**Type:** Feature

The session inspector's Worktree tab shows, beside the worktree's size, the free space of the
filesystem that worktree lives on — `<free> free of <total>` (`session-worktree-free-space`),
measured in the same calculation as the size (`df -Pk` beside the walk), so a target session's tab
shows the target's disk. When nothing could be measured it says **Unknown** and never a zero. Free
space below 25 GiB (`LOW_FREE_SPACE_BYTES` in `worktreeStatsFormat.ts`, shared with the queue rows)
is marked low (`data-low`, amber).

Full record: [`docs/dev/changesets/2026-11-30-worktree-free-disk-space.md`](../../../../docs/dev/changesets/2026-11-30-worktree-free-disk-space.md).
