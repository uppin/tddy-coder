//! An item's worktree (`#queue-truth` 10/12): where it is, how large, and whether it may be cleaned.

/// Where an item's session works, and whether that worktree may be cleaned (`#queue-truth` 10/12).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ItemWorktree {
    /// The daemon instance holding the worktree; empty for the queue's own host.
    #[serde(default)]
    pub host: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
    pub measured_at_unix_ms: u64,
    pub cleanup: WorktreeCleanup,
}

/// Whether a worktree may be cleaned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorktreeCleanup {
    /// Its session still runs.
    InUse,
    /// Uncommitted changes.
    Dirty,
    /// Commits its branch's remote does not have.
    Unpushed,
    /// Nothing would be lost by removing it.
    CleanAndPushed,
    /// It is gone.
    Removed,
}
