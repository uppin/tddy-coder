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
pub fn probe_checkout(fs: &dyn tddy_fs_contract::Fs, checkout: &Path) -> CheckoutProbe {
    let dot_git = checkout.join(".git");
    let metadata = match fs.metadata_follow(&dot_git) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return CheckoutProbe::NoGitDir;
        }
        Err(_) => return CheckoutProbe::Repository,
    };
    if metadata.kind == tddy_fs_contract::FsKind::Dir {
        return CheckoutProbe::Repository;
    }
    let Ok(pointer) = fs.read_to_string(&dot_git) else {
        return CheckoutProbe::Repository;
    };
    let Some(gitdir) = pointer
        .lines()
        .find_map(|line| line.strip_prefix("gitdir:"))
        .map(str::trim)
        .filter(|gitdir| !gitdir.is_empty())
    else {
        return CheckoutProbe::NoGitDir;
    };
    let resolved = checkout.join(gitdir);
    match fs.metadata_follow(&resolved) {
        Ok(metadata) if metadata.kind == tddy_fs_contract::FsKind::Dir => CheckoutProbe::Repository,
        Ok(_) => CheckoutProbe::MissingGitDir(resolved),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            CheckoutProbe::MissingGitDir(resolved)
        }
        Err(_) => CheckoutProbe::Repository,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_file_without_gitdir_line_probes_no_git_dir() {
        // Given a checkout whose .git file names no gitdir
        let checkout = tempfile::tempdir().unwrap();
        std::fs::write(checkout.path().join(".git"), "not a gitdir pointer\n").unwrap();

        // When it is probed
        let probed = probe_checkout(&tddy_fs_testing::DiskFs, checkout.path());

        // Then it is no git checkout at all
        assert_eq!(probed, CheckoutProbe::NoGitDir);
    }

    #[test]
    fn git_file_naming_existing_relative_gitdir_probes_repository() {
        // Given a checkout whose .git file names a relative gitdir that exists
        let checkout = tempfile::tempdir().unwrap();
        std::fs::create_dir(checkout.path().join("actual-gitdir")).unwrap();
        std::fs::write(checkout.path().join(".git"), "gitdir: actual-gitdir\n").unwrap();

        // When it is probed
        let probed = probe_checkout(&tddy_fs_testing::DiskFs, checkout.path());

        // Then it is a repository
        assert_eq!(probed, CheckoutProbe::Repository);
    }

    #[test]
    fn git_file_naming_missing_relative_gitdir_probes_missing_git_dir() {
        // Given a checkout whose .git file names a relative gitdir that does not exist
        let checkout = tempfile::tempdir().unwrap();
        std::fs::write(checkout.path().join(".git"), "gitdir: gone-gitdir\n").unwrap();

        // When it is probed
        let probed = probe_checkout(&tddy_fs_testing::DiskFs, checkout.path());

        // Then the pruned gitdir is named by its resolved path
        assert_eq!(
            probed,
            CheckoutProbe::MissingGitDir(checkout.path().join("gone-gitdir"))
        );
    }
}
