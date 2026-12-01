# 2026-11-30 — Free disk space beside the worktree size

**Type:** Feature · **Packages:** `tddy-worktree-service`, `tddy-tool-engine`, `tddy-daemon-rpc`,
`tddy-workspace-web`, `tddy-workqueue-web`, `tddy-service` (proto), `tddy-client-web` (generated) ·
Feature: [worktree-disk-usage-streaming.md](../../ft/web/worktree-disk-usage-streaming.md),
[session-worktree-inspector.md](../../ft/web/session-worktree-inspector.md),
[pr-stacking.md](../../ft/coder/pr-stacking.md)

## Problem

Every worktree's size was measured (`du -sk`) and streamed as `WorktreeRow` on `StreamWorktreeStats`,
but the operator could not see **how much room is left where that worktree lives**. Host free space
existed only for the daemon's own project dir (`tddy-host-service` `disk_for_project_dir`), which is
wrong for a target worktree.

## What changed

- **`filesystem_space.rs`** (new, `tddy-worktree-service`): the one measurement for every place a
  worktree can be — `df_command` (`df -Pk <path>`), `local_filesystem_space` (runs it on this host),
  `parse_df_portable` (the only interpreter of the numbers, so a local row and a target row can never
  disagree on units), `LOW_FREE_SPACE_BYTES` (25 GiB) and `free_space_is_low`.
- **`worktree_sizes.rs`**: the size walk now measures the filesystem beside the sizer
  (`WorktreeMeasurement`), persists free/total next to `disk_bytes` (`PersistedWorktreeSize` gains
  two `#[serde(default)]` fields) and carries them through `WorktreeSizeState` / `WorktreeSizeUpdate`.
- **`target_worktree_stats.rs`**: `measure` runs one more `run_on_target` (`df_command`); a `df` that
  fails leaves the free space unknown rather than failing a measurement that already holds the size.
- **`service.rs` / `service_helpers.rs`**: `WorktreeRow.filesystem_free_bytes` /
  `filesystem_total_bytes` (proto fields 11/12, TS regenerated) are filled from the calculator's
  state; an unmeasured filesystem reports 0/0 — unknown, never a guess, and never the daemon's own
  disk.
- **Agent tools** (`tddy-tool-engine`): `WorktreeEntry` (the `ListWorktrees` / `GetWorktree` answer)
  gains `filesystem_free_bytes` / `filesystem_total_bytes` (the parity test holds them to the proto
  descriptor's `WorktreeRow` field names) and `filesystem_space_low`.
- **`work_queue_status`** (`tddy-daemon-rpc`): each node whose session worktree this host has
  measured gains a `worktree_disk` block (`disk_bytes`, `filesystem_free_bytes`,
  `filesystem_total_bytes`, `filesystem_space_low`), joined by the node's session worktree path the
  way its effective branch is (recorded child session, then linked sessions), from the same size
  calculator the Worktrees screen streams from.
- **Web** (`tddy-workspace-web`, `tddy-workqueue-web`): the session Worktree tab shows
  `<free> free of <total>` (`session-worktree-free-space`) or **Unknown**; the planned-PR queue rows
  show `<size> · <free> free` (`WorkItemWorktreeDisk`, fed by `useWorkQueueWorktreeDisk` over the
  same stream). Free space below 25 GiB is marked low in both (`data-low`, amber).

## Decisions

- **One measurement, one parser** for local and target alike (`df -Pk`, POSIX, KiB blocks).
- **Cached with the size**: the same trigger (`CalculateWorktreeSize`, `StreamWorktreeStats`), the
  same cache, the same persistence file.
- **Unknown is 0/0, never a guess** — a failed `df`, an unreachable target or a never-measured row
  carries 0/0; the UI renders Unknown or omits the free part.
- **One low-space threshold** in each language: `filesystem_space::LOW_FREE_SPACE_BYTES` on the Rust
  side, `LOW_FREE_SPACE_BYTES` in `tddy-workspace-web` `worktreeStatsFormat.ts` (re-exported by
  `tddy-workqueue-web`) on the web side.

## Wrap-time measurements

- `service.rs`: **692 → 698** production lines (+6, the free-space field pass-through in the row
  builders). Still over budget; recorded in
  `packages/tddy-worktree-service/docs/code-issues/oversized-file-service.md`.

## Tests

`packages/tddy-worktree-service/tests/filesystem_space_unit.rs` (5 — the parser, including the
wrapped-device line), `tests/target_worktree_stats_acceptance.rs` (free space measured on the target;
the unreachable-target guard stays green), `tests/stream_worktree_stats_rpc.rs` (the cached local row
carries its filesystem), `packages/tddy-tool-engine/tests/worktree_entry_free_space.rs` (4 — the tool
answer mapping and the low flag), `packages/tddy-daemon-rpc` `worktree_disk.rs` unit tests (3 — the
status join), and the two Cypress component specs
(`SessionWorktreeTabFreeSpaceAcceptance.cy.tsx` 4,
`WorkItemWorktreeDiskAcceptance.cy.tsx` 5).
