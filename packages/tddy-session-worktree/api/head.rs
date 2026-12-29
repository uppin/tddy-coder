//! Reading a worktree's `HEAD`.

use std::path::Path;

/// Reads the commit a worktree is on.
pub trait HeadReader: Send + Sync {
    /// The worktree's `HEAD` commit.
    ///
    /// Returns an empty string when HEAD cannot be resolved — an unborn branch, an unreadable path,
    /// anything. Empty is honest; AC1 of `docs/ft/daemon/session-worktree-sync.md` forbids
    /// fabricating a sha, because a mirror that trusts one would be confidently wrong rather than
    /// merely uninformed.
    /// `worktree_root` is the root of a checkout and nothing else: unlike `git`, this does not walk
    /// up looking for a repository, because every caller already holds the root it means.
    fn read_head_commit(&self, worktree_root: &Path) -> String;
}
