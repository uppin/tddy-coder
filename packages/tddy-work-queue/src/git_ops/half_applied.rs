//! What a merge or a rebase leaves half-applied in a worktree, and how it is read and aborted.

use tddy_git_exec_contract::GitProgram;

use super::{ref_sha, run_git};

/// A sync operation that can be left half-applied in a worktree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sync {
    Merge,
    Rebase,
}

impl Sync {
    fn name(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Rebase => "rebase",
        }
    }

    /// Whether `dir` still holds the state `--abort` works from: `MERGE_HEAD` for a merge, the
    /// `rebase-merge`/`rebase-apply` directory for a rebase.
    ///
    /// A failure that never started one — `git merge` refusing because local changes would be
    /// overwritten, say — leaves neither, and aborting then reports "there is no merge to abort",
    /// which would bury the real reason under a bogus one.
    fn left_state_in(self, git: &GitProgram, dir: &std::path::Path) -> bool {
        match self {
            Self::Merge => ref_sha(git, dir, "MERGE_HEAD").is_some(),
            Self::Rebase => ["rebase-merge", "rebase-apply"]
                .iter()
                .any(|state| git_path(git, dir, state).is_some_and(|p| p.exists())),
        }
    }
}

/// The path `git` would use for `name` inside `dir`'s git directory — which for a linked worktree is
/// `<repo>/.git/worktrees/<name>/…`, not `<dir>/.git/…`.
fn git_path(git: &GitProgram, dir: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
    let out = run_git(git, dir, &["rev-parse", "--git-path", name]).ok()?;
    if !out.status.success() {
        return None;
    }
    let printed = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!printed.is_empty()).then(|| dir.join(printed))
}

/// Abort `operation` in `dir` when it left something behind, and say so when the abort fails.
///
/// The exit status is checked rather than discarded because both callers promise their own caller
/// that "nothing was left half-applied". An abort genuinely can fail — `index.lock` held by a
/// concurrent agent working in this very worktree is the case this exists for. Reporting a clean
/// worktree then would be a lie about the one state the operator most needs to know about, so the
/// failure is raised and names the worktree.
pub(super) fn abort_in_progress(
    git: &GitProgram,
    dir: &std::path::Path,
    operation: Sync,
) -> Result<(), tddy_session_store_api::api::error::WorkflowError> {
    if !operation.left_state_in(git, dir) {
        return Ok(());
    }
    let out = run_git(git, dir, &[operation.name(), "--abort"])?;
    if !out.status.success() {
        return Err(
            tddy_session_store_api::api::error::WorkflowError::WriteFailed(format!(
            "git {} --abort in {} failed, so the {} is still in progress there and the worktree \
             needs manual attention: {}",
            operation.name(),
            dir.display(),
            operation.name(),
            String::from_utf8_lossy(&out.stderr).trim()
        )),
        );
    }
    Ok(())
}

/// The paths a merge or rebase left unmerged in the index, sorted and deduplicated.
pub(super) fn unmerged_paths(
    git: &GitProgram,
    dir: &std::path::Path,
) -> Result<Vec<String>, tddy_session_store_api::api::error::WorkflowError> {
    let out = run_git(git, dir, &["diff", "--name-only", "--diff-filter=U"])?;
    let mut paths: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
        .collect();
    paths.sort();
    paths.dedup();
    Ok(paths)
}
