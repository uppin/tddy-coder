//! The values the Worktrees screen holds for one worktree: its diff summary and its size state.

use std::path::{Path, PathBuf};

use log::debug;

/// Lifecycle of a worktree's on-disk size calculation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreeSizeStatus {
    /// Never calculated and no walk currently in flight.
    None,
    /// A size walk is in progress (queued or running).
    Calculating,
    /// A size has been computed (in memory or persisted) and is available.
    Cached,
}

/// The current known size state of a single worktree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeSizeState {
    pub status: WorktreeSizeStatus,
    pub disk_bytes: Option<u64>,
    pub calculated_at_unix_ms: Option<i64>,
    /// The filesystem holding the worktree, measured in the same walk: `None` when it could not be
    /// measured (a failed `df`, an unreachable target) or has never been measured at all.
    pub filesystem_free_bytes: Option<u64>,
    pub filesystem_total_bytes: Option<u64>,
}

impl WorktreeSizeState {
    /// The state of a worktree never measured.
    #[must_use]
    pub fn none() -> Self {
        Self {
            status: WorktreeSizeStatus::None,
            disk_bytes: None,
            calculated_at_unix_ms: None,
            filesystem_free_bytes: None,
            filesystem_total_bytes: None,
        }
    }
}

/// A worktree's identity plus its git diff summary, but **without** the on-disk size walk.
///
/// The streaming size RPC builds rows from this and fills each worktree's disk size lazily, so it
/// never pays for an eager directory walk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeDiffRow {
    pub path: PathBuf,
    pub branch_label: String,
    pub changed_files: u32,
    pub lines_added: i64,
    pub lines_removed: i64,
}

/// What the Worktrees screen's snapshot holds for one worktree: its diff summary and the size state
/// the daemon's calculator has for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeSnapshotRow {
    pub diff: WorktreeDiffRow,
    pub size: WorktreeSizeState,
}

/// One `git diff --numstat HEAD` run: the paths it named, in git's order, and the totals over them.
///
/// The paths are what the Worktrees screen throws away and a session room's metadata keeps, so both
/// read the same measurement rather than each running their own diff and disagreeing about it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorktreeNumstat {
    /// The paths exactly as git printed them. Without `-z`, git C-quotes any path that is not plain
    /// ASCII (`"src/caf\303\251.rs"`) and writes a rename as `{old => new}`, so these are for
    /// display and comparison between two runs — not for opening a file with.
    pub paths: Vec<String>,
    pub changed_files: u32,
    pub lines_added: i64,
    pub lines_removed: i64,
}

/// Root directory for persisted per-project worktree stats (`{base}/projects/`).
pub fn projects_stats_cache_root(base: &Path) -> PathBuf {
    debug!("projects_stats_cache_root: base={:?}", base);
    base.join("projects")
}
