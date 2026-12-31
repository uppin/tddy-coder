//! Reading what a worktree lists: the port over the reads that first ask git, so a `.gitignore`'d
//! or `.git` path is never readable through them.

use std::path::Path;

use tddy_git_exec_contract::GitProgram;
use tddy_rpc::Status;
use tddy_worktree_service_rules::files::{WorktreeEntry, WorktreeFileContent};

/// The git-gated reads of a worktree's files.
pub trait WorktreeFiles: Send + Sync {
    /// The tracked and untracked-but-not-ignored files of `worktree_root`, relative to it.
    fn listed_files(&self, git: &GitProgram, worktree_root: &Path) -> Result<Vec<String>, Status>;

    /// The immediate children of `rel_path` that git lists, directories first.
    fn directory_entries(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        worktree_root: &Path,
        rel_path: &str,
    ) -> Result<Vec<WorktreeEntry>, Status>;

    /// A listed file as UTF-8, size-capped.
    fn read_utf8(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        worktree_root: &Path,
        rel_path: &str,
    ) -> Result<WorktreeFileContent, Status>;
}
