# 2026-11-30 — Free disk space beside the worktree size

**Type:** Feature

Every worktree measurement now also carries the free and total space of the filesystem **holding
that worktree**, measured where it lives: `worktree_sizes.rs` runs `df -Pk` beside the size walk and
persists the pair next to `disk_bytes`; `target_worktree_stats::measure` runs `df -Pk` on the target
(a failed `df` leaves the free space unknown, never a guess). One parser — the new
`filesystem_space` module (`df_command`, `local_filesystem_space`, `parse_df_portable`,
`LOW_FREE_SPACE_BYTES`, `free_space_is_low`) — reads both, so a local row and a target row can never
disagree on units. `WorktreeRow` gains `filesystem_free_bytes` / `filesystem_total_bytes`
(proto fields 11/12); `WorktreeSizeState` / `WorktreeSizeUpdate` carry them through.

`service.rs` grew 692 → 698 production lines (the field pass-through in the row builders); recorded
in `code-issues/oversized-file-service.md`.

Full record: [`docs/dev/changesets/2026-11-30-worktree-free-disk-space.md`](../../../../docs/dev/changesets/2026-11-30-worktree-free-disk-space.md).
