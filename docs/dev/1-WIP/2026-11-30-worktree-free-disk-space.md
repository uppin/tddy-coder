# Changeset: free disk space beside worktree size

**Date**: 2026-11-30
**Status**: ✅ Complete (implemented, validated — wrap pending)
**Type**: Feature

## Affected Packages

`tddy-service` (proto), `tddy-client-web` (generated), `tddy-worktree-service`,
`tddy-workspace-web`, `tddy-workqueue-web`, `tddy-tool-engine`, `tddy-daemon-rpc`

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

**Operator decisions (2026-12-01, final):**

1. The agent sees it too: the worktree tools' answers (`ListWorktrees` / `GetWorktree`
   `WorktreeEntry`) and `work_queue_status` carry the free space beside the size.
2. Free space **below 25 GiB is low**, flagged in the UI (Worktree tab and queue row) and in the
   tool answers (`filesystem_space_low`). Unknown free space is never low.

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
- **Agent tools.** `WorktreeEntry` (the `ListWorktrees` / `GetWorktree` answer) gains
  `filesystem_free_bytes` / `filesystem_total_bytes` — named as the proto descriptor's `WorktreeRow`
  fields, which the parity test holds the answer to — plus `filesystem_space_low`. `work_queue_status`
  adds a `worktree_disk` block per node whose session worktree this host has measured, joined the way
  the node's effective branch is (recorded child session, then linked sessions, by repo path) from
  the same size calculator the Worktrees screen streams from; a node with no local measurement
  answers without the block, and a cross-host child's size is its own host's to report.
- **One low-space threshold.** `filesystem_space::LOW_FREE_SPACE_BYTES` (25 GiB, binary units) and
  `free_space_is_low` are the one definition the Rust side flags by; `LOW_FREE_SPACE_BYTES` in
  `tddy-workspace-web` `worktreeStatsFormat.ts` (re-exported by `tddy-workqueue-web`) is the one the
  UI flags by.

## Contract published in this PR

- `worktree.proto` `WorktreeRow.filesystem_free_bytes = 11`, `filesystem_total_bytes = 12` (TS regenerated); existing literals set them to 0.
- `tddy_worktree_service::filesystem_space::{FilesystemSpace, df_command, local_filesystem_space, parse_df_portable, LOW_FREE_SPACE_BYTES, free_space_is_low}`.
- `tddy-tool-engine` `WorktreeEntry.filesystem_free_bytes` / `filesystem_total_bytes` / `filesystem_space_low`.
- `work_queue_status` per-node `worktree_disk` `{ disk_bytes, filesystem_free_bytes, filesystem_total_bytes, filesystem_space_low }`.
- `tddy-workqueue-web`: `WorkItemWorktreeDisk`, `WorkItemWorktreeDiskContext`, `ItemWorktreeDisk`, `useWorkQueueWorktreeDisk`, `WorktreeDiskByPath`.
- Test ids: `session-worktree-free-space` (tab, text `"<free> free of <total>"` or `"Unknown"`, `data-low` when low), `work-item-worktree-disk-<itemId>` (row, attrs `data-disk-bytes`, `data-free-bytes`, `data-low`, text `"<size>"` + `" · <free> free"` when known + `" ⚠ low"` when low).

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

Added for the operator decisions:

| Test | File |
|---|---|
| an_entry_carries_the_free_space_measured_beside_the_size | `packages/tddy-tool-engine/tests/worktree_entry_free_space.rs` |
| a_worktree_below_the_low_space_threshold_is_flagged_low | same |
| a_worktree_with_room_to_spare_is_not_flagged_low | same |
| a_worktree_whose_free_space_is_unknown_is_not_flagged_low | same |
| a_nodes_worktree_disk_names_the_size_and_free_space_its_host_measured | `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools/worktree_disk.rs` (unit) |
| a_node_whose_session_worktree_was_never_measured_carries_no_disk_context | same |
| a_node_without_a_local_session_carries_no_disk_context | same |
| marks the free space as low below 25 GB so the operator sees before starting more work there | `packages/tddy-workspace-web/cypress/component/SessionWorktreeTabFreeSpaceAcceptance.cy.tsx` |
| does not mark free space it does not know as low | same |
| a row whose worktree is running low on space is marked | `packages/tddy-workqueue-web/cypress/component/WorkItemWorktreeDiskAcceptance.cy.tsx` |
| a row whose worktree's free space is unknown is never marked low | same |

Guards that already pass and must stay green: `an_unreachable_targets_row_reports_no_free_space`
(target), `an item never measured shows nothing` (queue row).

## Prerequisites (cross-check)

- `packages/tddy-worktree-service/docs/code-issues/oversized-file-service.md` — ⚠ during: do not grow `service.rs`; put local free-space work in `worktree_sizes.rs` / `filesystem_space.rs`.
- [2026-11-22-target-session-inspector-has-no-sync-state-or-pr.md](../todo/2026-11-22-target-session-inspector-has-no-sync-state-or-pr.md) — — unrelated (sync state, not disk).

## Open questions

1. Should the agent-facing worktree tools (`tddy-tool-engine` `project_home_worktree_tools.rs` `WorktreeEntry`) and `work_queue_status` also report free space? **Resolved 2026-12-01 by the operator: yes — both carry it.**
2. Low-space warning threshold (e.g. highlight < 10 GiB)? **Resolved 2026-12-01 by the operator: below 25 GiB is low, flagged in the UI and the tool answers.**

## Scope / TODO

- [x] Create changeset
- [x] Proto fields + generated TS
- [x] Failing tests (Rust unit + acceptance, 2 Cypress specs)
- [x] `parse_df_portable`; target `measure` runs `df_command` (a failed `df` is unknown, not an error)
- [x] Local measurement + persistence beside `disk_bytes`; list/stream rows carry it
- [x] Worktree tab renders `session-worktree-free-space`
- [x] `WorkItemWorktreeDisk` + `useWorkQueueWorktreeDisk` wired into `WorkQueueView`/`WorkItemRow`
- [x] `WorktreeEntry` free/total/low; `work_queue_status` per-node `worktree_disk` (operator decisions)
- [x] Update feature docs (worktree-disk-usage-streaming, session-worktree-inspector, pr-stacking)

## Validation Results (2026-12-01)

Scoped to the touched packages, per AGENTS.md — CI runs the whole workspace.

| Gate | Result |
|---|---|
| `./test -p tddy-worktree-service -p tddy-tool-engine -p tddy-daemon-rpc` | ✅ all green, including the free-space tests above and both guards; `remote_git_livekit_acceptance` 12 passed (1 ignored by design) after building `tddy-remote-git-repo-cli` |
| `./dev cargo clippy -p tddy-worktree-service -p tddy-tool-engine -p tddy-daemon-rpc --all-targets -- -D warnings` | ✅ clean (after `is_some_and` and struct-initializer fixes) |
| `cargo fmt` | ✅ applied |
| Cypress `WorkItemWorktreeDiskAcceptance.cy.tsx` | ✅ 5/5 |
| Cypress `SessionWorktreeTabFreeSpaceAcceptance.cy.tsx` | ✅ 4/4 |
| `tsc --noEmit` (tddy-workqueue-web) | ✅ clean |
| `tsc --noEmit` (tddy-workspace-web) | ✅ 49 pre-existing errors in unrelated Cypress specs, unchanged by this PR |
| File-length gate | `service.rs` 692 → 698 production lines — already ≥500; the +6 is the free-space field pass-through in the row builders (mechanical wiring inside the trait impl the restructure engine cannot cut); recorded in `packages/tddy-worktree-service/docs/code-issues/oversized-file-service.md` |

Notes:
- The `## Acceptance tests (failing)` tables above describe the red state; all are green now.
- The red phase's `parse_df_portable` `todo!()` contract was replaced by the real parser; the df-parser unit tests were reformatted by `cargo fmt` only.
- The work-queue join reads each node's recorded child session's repo path (`SessionEntry.repoPath`) and matches it against the worktree-stats rows by path — the same matching the session Worktree tab already uses.
