# Changeset: free disk space beside worktree size

**Date**: 2026-11-30
**Status**: 🚧 In Progress (planned + red)
**Type**: Feature

## Affected Packages

`tddy-service` (proto), `tddy-client-web` (generated), `tddy-worktree-service`,
`tddy-workspace-web`, `tddy-workqueue-web`, `tddy-tool-engine` (optional, see Open questions)

## Related Feature Documentation

- [docs/ft/web/worktree-disk-usage-streaming.md](../../ft/web/worktree-disk-usage-streaming.md) — size lifecycle (None → Calculating → Cached)
- [docs/ft/web/session-worktree-inspector.md](../../ft/web/session-worktree-inspector.md) — the Worktree tab
- [docs/ft/coder/pr-stacking.md](../../ft/coder/pr-stacking.md) — work-queue rows
- Work item n26 (queue `01a20f10-4a30-7df1-8c63-d12aec760d68`)

## Summary

Each worktree's size is already measured (`du -sk`, locally by `worktree_sizes.rs`, on SSH/Coder
targets by `target_worktree_stats.rs`) and streamed as `WorktreeRow` on `StreamWorktreeStats`, with
`CalculateWorktreeSize` as the explicit trigger. What the operator lacks is **how much room is left
where that worktree lives**. Host free space exists only for the daemon's own project dir
(`tddy-host-service` `disk_for_project_dir`), which is wrong for a target worktree.

State B: every `WorktreeRow` carries `filesystem_free_bytes` / `filesystem_total_bytes` of the
filesystem holding the worktree, measured **where the worktree lives** in the same measurement as
`disk_bytes` (same trigger, same cache, same lifecycle). The Worktree tab shows it beside the size;
every work-queue row shows its worktree's latest cached size and free space.

## Design

- **One measurement, one parser.** Both local and target measure with `df -Pk <worktree>` (POSIX
  output, KiB blocks) and read it with `filesystem_space::parse_df_portable` — the only interpreter
  of the numbers, so local and target rows cannot disagree on units. Target: one more
  `run_on_target` in `target_worktree_stats::measure`. Local: run beside the sizer in
  `worktree_sizes.rs` (through the existing `Fs`/process seam, not `sysinfo` — `sysinfo` only sees
  local mounts and `host_stats::select_mount_for_path` is in a crate the worktree service does not
  depend on).
- **Cached with the size.** Free/total are persisted next to `disk_bytes` in the per-project sizes
  file (`PersistedWorktreeSize` gains two `#[serde(default)]` fields) so `ListWorktreesForProject`
  and a fresh stream return the latest cached pair.
- **Unknown is 0/0, never a guess.** A failed `df`, an unreachable target, or a never-measured row
  carry 0/0; the UI renders "Unknown" (tab) or omits the "free" part (queue row). Never fall back to
  the daemon's own disk.
- **Trigger.** No new RPC: `CalculateWorktreeSize` and `StreamWorktreeStats{recalculate_all}` already
  are the explicit triggers from daemon/desktop; free space rides them.
- **Work-queue rows.** `WorkItemWorktreeDiskContext` (item id → `ItemWorktreeDisk`) mirrors
  `WorkItemCommitCountsContext`. `WorkQueueView` feeds it by joining the project's worktree-stats
  rows to each item's session worktree path (hook `useWorkQueueWorktreeDisk`, mirroring
  `useWorkQueueCommitCounts`); `WorkItemRow` renders `<WorkItemWorktreeDisk itemId>` next to the
  commit counts. Format with the existing `formatDiskBytes` (binary units).

## Contract published in this PR

- `worktree.proto` `WorktreeRow.filesystem_free_bytes = 11`, `filesystem_total_bytes = 12` (TS regenerated); existing literals set them to 0.
- `tddy_worktree_service::filesystem_space::{FilesystemSpace, df_command, parse_df_portable}` (`parse_df_portable` is `todo!()`).
- `tddy-workqueue-web`: `WorkItemWorktreeDisk`, `WorkItemWorktreeDiskContext`, `ItemWorktreeDisk` (component renders nothing yet).
- Test ids: `session-worktree-free-space` (tab, text `"<free> free of <total>"` or `"Unknown"`), `work-item-worktree-disk-<itemId>` (row, attrs `data-disk-bytes`, `data-free-bytes`, text `"<size>"` + `" · <free> free"` when known).

## Acceptance tests (failing)

| Test | File |
|---|---|
| a_linux_df_line_gives_free_and_total_bytes | `packages/tddy-worktree-service/tests/filesystem_space_unit.rs` |
| a_macos_df_line_gives_free_and_total_bytes | same |
| a_long_device_name_wrapped_onto_its_own_line_is_still_read | same |
| output_with_no_filesystem_line_is_unknown | same |
| an_error_message_is_unknown | same |
| a_target_worktrees_row_carries_the_free_space_of_the_filesystem_holding_it | `packages/tddy-worktree-service/tests/target_worktree_stats_acceptance.rs` |
| a_cached_local_row_carries_the_free_space_of_its_filesystem | `packages/tddy-worktree-service/tests/stream_worktree_stats_rpc.rs` |
| shows the free space of the worktree's filesystem beside its size | `packages/tddy-workspace-web/cypress/component/SessionWorktreeTabFreeSpaceAcceptance.cy.tsx` |
| says the free space is unknown rather than showing zero | same |
| the row shows its worktree's size and the free space beside it | `packages/tddy-workqueue-web/cypress/component/WorkItemWorktreeDiskAcceptance.cy.tsx` |
| a worktree whose free space is unknown shows its size alone | same |

Guards that already pass and must stay green: `an_unreachable_targets_row_reports_no_free_space`
(target), `an item never measured shows nothing` (queue row).

## Prerequisites (cross-check)

- `packages/tddy-worktree-service/docs/code-issues/oversized-file-service.md` — ⚠ during: do not grow `service.rs`; put local free-space work in `worktree_sizes.rs` / `filesystem_space.rs`.
- [2026-11-22-target-session-inspector-has-no-sync-state-or-pr.md](../todo/2026-11-22-target-session-inspector-has-no-sync-state-or-pr.md) — — unrelated (sync state, not disk).

## Open questions

1. Should the agent-facing worktree tools (`tddy-tool-engine` `project_home_worktree_tools.rs` `WorktreeEntry`) and `work_queue_status` also report free space? Planned as out of scope.
2. Low-space warning threshold (e.g. highlight < 10 GiB)? Not planned.

## Scope / TODO

- [x] Create changeset
- [x] Proto fields + generated TS
- [x] Failing tests (Rust unit + acceptance, 2 Cypress specs)
- [ ] `parse_df_portable`; target `measure` runs `df_command`
- [ ] Local measurement + persistence beside `disk_bytes`; list/stream rows carry it
- [ ] Worktree tab renders `session-worktree-free-space`
- [ ] `WorkItemWorktreeDisk` + `useWorkQueueWorktreeDisk` wired into `WorkQueueView`/`WorkItemRow`
- [ ] Update feature docs (worktree-disk-usage-streaming, session-worktree-inspector)
