//! What a worktree holds that its remote does not: the sync state the Worktree tab shows and the
//! loss a removal would incur, as values.

/// How a branch relates to its upstream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncStatus {
    InSync,
    /// Local commits the upstream lacks.
    Unpushed,
    /// Upstream commits the local branch lacks.
    Unpulled,
    /// Both.
    Diverged,
    /// No upstream yet.
    Unpublished,
}

/// One commit, as a list row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitLine {
    pub sha: String,
    pub subject: String,
}

/// How a path differs from `HEAD`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirtyChange {
    Modified,
    Staged,
    Untracked,
    Deleted,
    Renamed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirtyFile {
    pub path: String,
    pub change: DirtyChange,
}

/// A worktree's state as the Worktree tab shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncState {
    pub branch: String,
    /// `origin/<branch>`; `None` when unpublished.
    pub upstream: Option<String>,
    pub status: SyncStatus,
    /// Oldest first.
    pub unpushed: Vec<CommitLine>,
    /// Oldest first.
    pub unpulled: Vec<CommitLine>,
    pub dirty_files: Vec<DirtyFile>,
}

impl SyncState {
    /// Pull is offered only when it can fast-forward: unpulled and nothing unpushed.
    pub fn can_pull(&self) -> bool {
        self.status == SyncStatus::Unpulled
    }

    /// Push is offered when there is something to push and nothing to pull first.
    pub fn can_push(&self) -> bool {
        matches!(self.status, SyncStatus::Unpushed | SyncStatus::Unpublished)
    }
}

/// Why a sync-state read or action failed (git output included).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeSyncError(pub String);

impl std::fmt::Display for WorktreeSyncError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for WorktreeSyncError {}

/// How many unpushed commits a loss lists; [`WorktreeLoss::unpushed_count`] counts them all.
pub const LISTED_UNPUSHED_COMMITS: usize = 20;

/// What removing one worktree would lose.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorktreeLoss {
    /// Uncommitted files, in `git status` order.
    pub dirty_files: Vec<DirtyFile>,
    /// Commits no remote and not the base hold, newest first, at most [`LISTED_UNPUSHED_COMMITS`].
    pub unpushed: Vec<CommitLine>,
    /// How many such commits there are in all.
    pub unpushed_count: u32,
}

impl WorktreeLoss {
    /// Whether removing the worktree would lose nothing.
    pub fn is_empty(&self) -> bool {
        self.dirty_files.is_empty() && self.unpushed_count == 0
    }
}
