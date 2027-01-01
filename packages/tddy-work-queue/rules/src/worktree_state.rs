//! Whether an item's worktree may be cleaned (`#queue-truth` 10/12).

use tddy_changeset_format::changeset::WorktreeCleanup;

/// The signal an item's worktree state is shown under.
pub const WORKTREE_STATE_KEY: &str = "worktree.state";

/// What the worktree service saw of a worktree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorktreeObservation {
    pub exists: bool,
    pub session_running: bool,
    pub dirty: bool,
    pub unpushed_commits: u32,
}

/// The cleanup state of what was seen: gone → removed; a running session → in use; then dirty,
/// then unpushed; otherwise clean and pushed.
pub fn cleanup_state(seen: &WorktreeObservation) -> WorktreeCleanup {
    // TODO(worktree-link): implement
    let _ = seen;
    WorktreeCleanup::InUse
}

/// Whether a worktree in `state` may be removed without losing work.
pub fn cleanable(state: WorktreeCleanup) -> bool {
    // TODO(worktree-link): implement
    let _ = state;
    false
}
