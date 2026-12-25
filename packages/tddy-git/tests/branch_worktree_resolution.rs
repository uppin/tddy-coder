//! Branch worktree resolution never returns a home checkout: a project's or a session's own
//! detached home (`<repo>/.worktrees/<project>/home`, `…/homes/<session_id>`) belongs to the
//! session it was cut for, so a start asked to work on a branch is never placed in one —
//! whatever its HEAD happens to equal.

use std::fs;
use std::path::{Path, PathBuf};
use tddy_workspace_bins::git_stub::git_program;

use tddy_git::try_find_existing_worktree_for_branch_ref;

fn scratch(label: &str) -> PathBuf {
    let base =
        std::env::temp_dir().join(format!("tddy-git-homes-{}-{}", label, std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).expect("scratch dir");
    base
}

fn a_repo_with_trunk_main(repo: &Path) {
    run(repo, &["init"]);
    run(repo, &["config", "user.email", "ada@example.com"]);
    run(repo, &["config", "user.name", "Ada"]);
    fs::write(repo.join("README.md"), "# qape\n").expect("the trunk file");
    run(repo, &["add", "README.md"]);
    run(repo, &["commit", "-m", "trunk"]);
    run(repo, &["branch", "-M", "main"]);
}

fn run(cwd: &Path, args: &[&str]) {
    let output = tddy_workspace_bins::git_stub::command()
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn the_trunk_tip(repo: &Path) -> String {
    let output = tddy_workspace_bins::git_stub::command()
        .args(["rev-parse", "main"])
        .current_dir(repo)
        .output()
        .expect("rev-parse runs");
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

fn a_detached_home_checkout(repo: &Path, path: &Path) {
    run(
        repo,
        &[
            "worktree",
            "add",
            "--detach",
            path.to_str().expect("utf-8 path"),
            "main",
        ],
    );
}

#[test]
fn a_session_home_at_the_branch_tip_is_never_returned_for_the_branch() {
    // Given — a project whose home area holds another session's detached checkout at the trunk
    // tip, and a local branch `feature/oauth` whose tip is that same commit
    let base = scratch("session-home");
    let repo = base.join("repo");
    fs::create_dir_all(&repo).expect("repo dir");
    a_repo_with_trunk_main(&repo);
    run(&repo, &["branch", "feature/oauth", "main"]);
    let home = repo
        .join(".worktrees")
        .join("qape")
        .join("homes")
        .join("orch-01a2");
    a_detached_home_checkout(&repo, &home);

    // When the branch a start asked to work on is resolved
    let resolved =
        try_find_existing_worktree_for_branch_ref(&git_program(), &repo, "feature/oauth")
            .expect("resolution reads the worktree list");

    // Then no checkout is returned: the home belongs to another session
    assert_eq!(
        resolved, None,
        "a home checkout is never returned for a branch, whatever its tip"
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn the_legacy_shared_home_is_never_returned_for_the_branch() {
    // Given — the shared home checkout projects cut before sessions had their own, detached at
    // the trunk tip a new branch shares
    let base = scratch("shared-home");
    let repo = base.join("repo");
    fs::create_dir_all(&repo).expect("repo dir");
    a_repo_with_trunk_main(&repo);
    run(&repo, &["branch", "feature/oauth", "main"]);
    let home = repo.join(".worktrees").join("qape").join("home");
    a_detached_home_checkout(&repo, &home);

    // When the branch a start asked to work on is resolved
    let resolved =
        try_find_existing_worktree_for_branch_ref(&git_program(), &repo, "feature/oauth")
            .expect("resolution reads the worktree list");

    // Then the shared home is not it
    assert_eq!(
        resolved, None,
        "the legacy shared home is never returned for a branch"
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn the_branchs_own_worktree_is_returned_when_a_home_shares_its_tip() {
    // Given — the branch checked out in its own worktree beside a home detached at the same tip
    let base = scratch("own-worktree");
    let repo = base.join("repo");
    fs::create_dir_all(&repo).expect("repo dir");
    a_repo_with_trunk_main(&repo);
    run(&repo, &["branch", "feature/oauth", "main"]);
    let home = repo
        .join(".worktrees")
        .join("qape")
        .join("homes")
        .join("orch-01a2");
    a_detached_home_checkout(&repo, &home);
    let own = repo.join(".worktrees").join("oauth-owner");
    run(
        &repo,
        &[
            "worktree",
            "add",
            own.to_str().expect("utf-8 path"),
            "feature/oauth",
        ],
    );
    assert_eq!(
        the_trunk_tip(&repo),
        head_of(&own),
        "the fixture: the branch worktree and the home sit at the same tip"
    );

    // When the branch a start asked to work on is resolved
    let resolved =
        try_find_existing_worktree_for_branch_ref(&git_program(), &repo, "feature/oauth")
            .expect("resolution reads the worktree list")
            .expect("the branch has a worktree of its own");

    // Then it is the branch's worktree, never the home
    assert_eq!(
        resolved.canonicalize().expect("the worktree resolves"),
        own.canonicalize().expect("the fixture resolves"),
        "the worktree checked out on the branch is the one reused"
    );

    let _ = fs::remove_dir_all(&base);
}

fn head_of(worktree: &Path) -> String {
    let output = tddy_workspace_bins::git_stub::command()
        .args(["rev-parse", "HEAD"])
        .current_dir(worktree)
        .output()
        .expect("rev-parse runs");
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}
