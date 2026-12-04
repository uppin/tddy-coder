//! Whether a session room's checkout is a usable git checkout, read from `.git` without running git.
//!
//! A project-home session's checkout is a linked worktree under `.worktrees/<project>/homes/<id>`.
//! When that worktree is pruned but its directory survives, its `.git` file names a gitdir that no
//! longer exists, and every git command in it fails — five of them every poll tick, forever
//! (2,915 ticks in the 2026-12-04 Desktop log). This tells that case apart before any git runs.

use std::path::{Path, PathBuf};

/// What `.git` in a checkout says about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckoutProbe {
    /// A `.git` directory, or a `.git` file naming a gitdir that exists.
    Repository,
    /// No `.git` at all.
    NoGitDir,
    /// A `.git` file whose `gitdir:` names a directory that does not exist (a pruned worktree).
    MissingGitDir(PathBuf),
}

/// Probe `checkout` (a directory that exists) by reading its `.git`.
#[must_use]
pub fn probe_checkout(fs: &dyn tddy_fs::Fs, checkout: &Path) -> CheckoutProbe {
    // TODO(home-snapshot): implement — read `.git`; a file's `gitdir:` line names the git dir.
    let _ = (fs, checkout);
    CheckoutProbe::Repository
}
