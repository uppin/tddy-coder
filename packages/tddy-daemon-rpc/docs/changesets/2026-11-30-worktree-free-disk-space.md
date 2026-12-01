# 2026-11-30 — `work_queue_status` reports each node's worktree disk

**Type:** Feature

Each node whose session worktree this host has measured gains a `worktree_disk` block
(`disk_bytes`, `filesystem_free_bytes`, `filesystem_total_bytes`, `filesystem_space_low`) — the
item's worktree's latest cached size and the free space of the filesystem holding it, read from the
same size calculator the Worktrees screen and `ListWorktrees` answer from
(`exec_tool/work_queue_tools/worktree_disk.rs`). The worktree is resolved the way the node's
effective branch is: the recorded child session's repo path first, then the linked sessions'. A node
with no local measurement answers without the block — a cross-host child's size is its own host's to
report, and an unmeasured one is not a zero.

Full record: [`docs/dev/changesets/2026-11-30-worktree-free-disk-space.md`](../../../../docs/dev/changesets/2026-11-30-worktree-free-disk-space.md).
