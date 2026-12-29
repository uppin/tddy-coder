//! Where a conversation's worktree lives.

/// Where conversation worktrees live, relative to the session worktree. Added to the repository's
/// `info/exclude` on first use, so it never shows in the caller's `git status`.
pub const SUBAGENT_WORKTREES_DIR: &str = "tmp/subagent-worktrees";
