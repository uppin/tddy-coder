//! What the worktree service announces when it changes a checkout, for a listener that keeps a view
//! of the checkouts (`#queue-truth` 10/12: the work queue's item shows its worktree).

/// Which checkout changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangedWorktree {
    /// The checkout at this path of the project — removed or cleaned.
    Path(std::path::PathBuf),
    /// The worktree of this session — cut again by a restore.
    Session(String),
}

/// One change to a checkout, made on behalf of `os_user` in `project_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeChange {
    pub os_user: String,
    pub project_id: String,
    pub worktree: ChangedWorktree,
}

/// Told of each checkout change once it succeeded. It must not block: the service calls it on the
/// request's own path.
pub trait WorktreeChanges: Send + Sync {
    fn changed(&self, change: WorktreeChange);
}
