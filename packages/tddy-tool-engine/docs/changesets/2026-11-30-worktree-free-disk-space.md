# 2026-11-30 — The agent's worktree answers carry free space and a low-space flag

**Type:** Feature

`WorktreeEntry` — the `ListWorktrees` / `GetWorktree` answer — gains `filesystem_free_bytes` /
`filesystem_total_bytes` (named as the proto descriptor's `WorktreeRow` fields, which
`worktree_tools_parity.rs` holds the answer to) and `filesystem_space_low`: free space below 25 GiB
(`tddy_worktree_service::filesystem_space::LOW_FREE_SPACE_BYTES`) is low, and unknown free space is
never low. The figures come from the same size calculator the Worktrees screen streams from, so the
agent and the screen quote one measurement. `ListWorktrees`' description names the new fields.

Full record: [`docs/dev/changesets/2026-11-30-worktree-free-disk-space.md`](../../../../docs/dev/changesets/2026-11-30-worktree-free-disk-space.md).
