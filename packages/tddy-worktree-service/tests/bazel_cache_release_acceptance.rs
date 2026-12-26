//! Removing or clearing a worktree on the daemon's own host deletes its Bazel output base.
//!
//! One test: it points the process's `HOME` at a temporary home, which no other test may see.

mod bazel_cache_support;

use std::path::Path;

use bazel_cache_support::ABazelHost;
use pretty_assertions::assert_eq;
use tddy_worktree_service::worktrees::{
    clean_worktree_under_repo, force_remove_worktree_under_repo, remove_worktree_under_repo,
};

fn git(cwd: &Path, args: &[&str]) {
    let status = tddy_workspace_bins::git_stub::command()
        .current_dir(cwd)
        .args(args)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?} failed");
}

#[test]
fn each_way_of_removing_or_clearing_a_worktree_deletes_its_output_base() {
    // Given a repository with four worktrees, each with an output base
    let host = ABazelHost::new();
    std::env::set_var("HOME", host.home());
    std::env::remove_var("XDG_CACHE_HOME");
    let repo = host.a_worktree("main");
    git(&repo, &["init"]);
    git(&repo, &["config", "user.email", "t@e.st"]);
    git(&repo, &["config", "user.name", "t"]);
    std::fs::write(repo.join("README.md"), "x\n").unwrap();
    git(&repo, &["add", "README.md"]);
    git(&repo, &["commit", "-m", "init"]);
    let [removed, forced, cleared, untouched] =
        ["removed", "forced", "cleared", "untouched"].map(|name| {
            let worktree = host.a_removed_worktree(name);
            git(
                &repo,
                &["worktree", "add", worktree.to_str().unwrap(), "-b", name],
            );
            (host.an_output_base_of(&worktree), worktree)
        });

    // When
    let program = tddy_workspace_bins::git_stub::git_program();
    remove_worktree_under_repo(&program, &repo, &removed.1).expect("the removal");
    force_remove_worktree_under_repo(&program, &tddy_fs_testing::DiskFs, &repo, &forced.1)
        .expect("the forced removal");
    clean_worktree_under_repo(&program, &repo, &cleared.1).expect("the clear");

    // Then
    assert_eq!(
        [&removed, &forced, &cleared, &untouched].map(|(base, _)| base.exists()),
        [false, false, false, true]
    );
}
