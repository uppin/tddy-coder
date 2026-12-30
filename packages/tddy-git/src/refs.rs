//! Branch and ref names: local-name derivation, ref validation, slugs and free branch names.

use std::collections::HashSet;
use std::path::Path;
use tddy_git_exec_contract::GitProgram;

pub use tddy_git_api::api::{
    local_branch_name, local_branch_name_for_remote, slugify_for_branch,
    validate_chain_pr_integration_base_ref, validate_integration_base_ref,
};

/// The first `<branch>-<n>` (`n` from 1) that no local branch in `repo_root` holds — the name
/// [`create_worktree_with_retry`](crate::create_worktree_with_retry) would land on, computed without creating a branch or a worktree.
///
/// Used for the `suggested_branch_name` a refused session creation reports, which pre-fills the
/// operator's rename field, so the answer has to be usable as-is. A repo whose branches cannot be
/// listed (not a git repository, no `git`) reports no branch as taken and so suggests `<branch>-1`,
/// the same name the retry loop would try first.
///
/// See docs/ft/daemon/session-branch-conflict.md.
#[must_use]
pub fn first_free_suffixed_branch_name(git: &GitProgram, repo_root: &Path, branch: &str) -> String {
    let taken = local_branch_names(git, repo_root);
    let mut suffix = 1u32;
    loop {
        let candidate = format!("{branch}-{suffix}");
        if !taken.contains(&candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

/// Every local branch name in `repo_root`, or an empty set when its refs cannot be listed.
fn local_branch_names(git: &GitProgram, repo_root: &Path) -> HashSet<String> {
    let Ok(out) = git
        .command()
        .args(["for-each-ref", "--format=%(refname)", "refs/heads"])
        .current_dir(repo_root)
        .output()
    else {
        return HashSet::new();
    };
    if !out.status.success() {
        return HashSet::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| line.trim().strip_prefix("refs/heads/"))
        .map(str::to_string)
        .collect()
}

/// The local branch name behind a reference offered by a remote-branch picker.
#[cfg(test)]
mod local_branch_name_tests {
    use super::*;

    #[test]
    fn strips_the_remote_prefix_from_a_remote_tracking_name() {
        // Given / When — the form `ListProjectBranches` offers
        let branch = local_branch_name("origin/feature/attach-docs/attach-store");

        // Then
        assert_eq!(branch, "feature/attach-docs/attach-store");
    }

    #[test]
    fn leaves_a_name_that_is_already_local_unchanged() {
        // Given / When
        let branch = local_branch_name("feature/attach-docs/attach-store");

        // Then
        assert_eq!(branch, "feature/attach-docs/attach-store");
    }

    #[test]
    fn strips_only_one_remote_prefix_so_a_local_origin_branch_keeps_its_name() {
        // Given / When — `refs/heads/origin/legacy` is a legal local branch; stripping twice renames it
        let branch = local_branch_name("origin/origin/legacy");

        // Then
        assert_eq!(branch, "origin/legacy");
    }

    #[test]
    fn trims_surrounding_whitespace() {
        // Given / When
        let branch = local_branch_name("  origin/master\n");

        // Then
        assert_eq!(branch, "master");
    }
}
