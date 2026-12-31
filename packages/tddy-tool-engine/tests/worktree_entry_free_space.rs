//! The agent's worktree answers say how much room is left where the worktree lives, and say when
//! that room is running low.
//!
//! The mapping is `WorktreeSnapshotRow -> WorktreeEntry`, the row the Worktrees screen holds and
//! `ListWorktrees` / `GetWorktree` answer with.
//!
//! Changeset: docs/dev/1-WIP/2026-11-30-worktree-free-disk-space.md.

use pretty_assertions::assert_eq;
use tddy_tool_engine::project_home_worktree_tools::WorktreeEntry;
use tddy_worktree_service_rules::sizes::{
    WorktreeDiffRow, WorktreeSizeState, WorktreeSizeStatus, WorktreeSnapshotRow,
};

fn a_snapshot_row_with(free: Option<u64>, total: Option<u64>) -> WorktreeSnapshotRow {
    WorktreeSnapshotRow {
        diff: WorktreeDiffRow {
            path: "/repo/.worktrees/feat-x".into(),
            branch_label: "feat/x".into(),
            changed_files: 1,
            lines_added: 2,
            lines_removed: 0,
        },
        size: WorktreeSizeState {
            status: WorktreeSizeStatus::Cached,
            disk_bytes: Some(3_000_000_000),
            calculated_at_unix_ms: Some(1),
            filesystem_free_bytes: free,
            filesystem_total_bytes: total,
        },
    }
}

#[test]
fn an_entry_carries_the_free_space_measured_beside_the_size() {
    // Given a worktree whose filesystem was measured with it
    // When
    let entry = WorktreeEntry::from(a_snapshot_row_with(Some(100), Some(1_000)));

    // Then the answer carries both figures
    assert_eq!(
        (entry.filesystem_free_bytes, entry.filesystem_total_bytes),
        (Some(100), Some(1_000))
    );
}

#[test]
fn a_worktree_below_the_low_space_threshold_is_flagged_low() {
    // Given a worktree whose filesystem has less room left than the low-space threshold
    let free = tddy_worktree_service_api::api::filesystem_space::LOW_FREE_SPACE_BYTES - 1;

    // When
    let entry = WorktreeEntry::from(a_snapshot_row_with(Some(free), Some(free * 4)));

    // Then the answer flags it low, so an orchestrator knows before starting another session there
    assert!(entry.filesystem_space_low);
}

#[test]
fn a_worktree_with_room_to_spare_is_not_flagged_low() {
    // Given a worktree whose filesystem has more room left than the low-space threshold
    let free = tddy_worktree_service_api::api::filesystem_space::LOW_FREE_SPACE_BYTES;

    // When
    let entry = WorktreeEntry::from(a_snapshot_row_with(Some(free), Some(free * 4)));

    // Then
    assert!(!entry.filesystem_space_low);
}

#[test]
fn a_worktree_whose_free_space_is_unknown_is_not_flagged_low() {
    // Given a worktree whose filesystem could not be measured
    // When
    let entry = WorktreeEntry::from(a_snapshot_row_with(None, None));

    // Then the answer carries no figures and no flag — it never guesses
    assert_eq!(
        (
            entry.filesystem_free_bytes,
            entry.filesystem_total_bytes,
            entry.filesystem_space_low,
        ),
        (None, None, false)
    );
}
