//! Acceptance: starting a session on a branch this host has never fetched fetches it first.
//!
//! Observed on a remote host: `StartSession` with `work_on_selected_branch` failed with
//! "invalid reference" because the branch was pushed from *another* clone — `origin` has it, but this
//! checkout has neither a local branch nor `refs/remotes/origin/<branch>`. The setup only fetched the
//! integration base, so `git worktree add` had nothing to resolve. The workaround (scratch branch +
//! agent `checkout -B`) then left `Changeset.branch` holding the scratch name, which made the work
//! item record it and `work_item_assign_pr` refuse the real PR.
//!
//! Changeset: docs/dev/1-WIP/2026-11-30-start-fetches-unfetched-branch.md

use std::fs;
use std::path::{Path, PathBuf};

use tddy_changeset::changeset::BranchWorktreeIntent;
use tddy_changeset::changeset::{read_changeset, write_changeset, Changeset, ChangesetWorkflow};
use tddy_session_worktree::worktree::{
    setup_worktree_for_session_with_integration_base,
    setup_worktree_for_session_with_optional_chain_base,
};

fn scratch(label: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "tddy-unfetched-branch-{}-{}",
        label,
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

fn git(repo: &Path, args: &[&str]) -> String {
    let out = tddy_workspace_bins::git_stub::command()
        .args(args)
        .current_dir(repo)
        .output()
        .expect("git");
    assert!(
        out.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// `origin` carries `master` and `branch`, but `branch` was pushed from a *second* clone after this
/// host's checkout last fetched — so the checkout has no local branch and no remote-tracking ref.
fn a_host_that_never_fetched(base: &Path, branch: &str) -> PathBuf {
    let origin = base.join("origin.git");
    git(
        base,
        &[
            "init",
            "--bare",
            "--initial-branch=master",
            origin.to_str().unwrap(),
        ],
    );

    let repo = base.join("repo");
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--initial-branch=master"]);
    git(&repo, &["config", "user.email", "operator@example.com"]);
    git(&repo, &["config", "user.name", "Operator"]);
    fs::write(repo.join("README.md"), "stack\n").unwrap();
    git(&repo, &["add", "README.md"]);
    git(&repo, &["commit", "-m", "initial"]);
    git(
        &repo,
        &["remote", "add", "origin", origin.to_str().unwrap()],
    );
    git(&repo, &["push", "-u", "origin", "master"]);

    let other = base.join("other-host");
    git(
        base,
        &["clone", origin.to_str().unwrap(), other.to_str().unwrap()],
    );
    git(&other, &["config", "user.email", "operator@example.com"]);
    git(&other, &["config", "user.name", "Operator"]);
    git(&other, &["checkout", "-b", branch]);
    fs::write(other.join("badge.rs"), "pub struct Badge;\n").unwrap();
    git(&other, &["add", "badge.rs"]);
    git(&other, &["commit", "-m", "expired sign-in badge"]);
    git(&other, &["push", "-u", "origin", branch]);

    let remote_tracking = format!("refs/remotes/origin/{branch}");
    let probe = tddy_workspace_bins::git_stub::command()
        .args(["rev-parse", "--verify", "--quiet", &remote_tracking])
        .current_dir(&repo)
        .output()
        .unwrap();
    assert!(
        !probe.status.success(),
        "precondition: host must not know {remote_tracking}"
    );
    repo
}

/// The host authored `branch` itself and pushed it, but the remote is now unreachable (an offline
/// host, or the remote is gone): the checkout holds the local branch but every fetch fails.
fn a_host_that_authored_the_branch_but_lost_the_remote(base: &Path, branch: &str) -> PathBuf {
    let origin = base.join("origin.git");
    git(
        base,
        &[
            "init",
            "--bare",
            "--initial-branch=master",
            origin.to_str().unwrap(),
        ],
    );

    let repo = base.join("repo");
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--initial-branch=master"]);
    git(&repo, &["config", "user.email", "operator@example.com"]);
    git(&repo, &["config", "user.name", "Operator"]);
    fs::write(repo.join("README.md"), "stack\n").unwrap();
    git(&repo, &["add", "README.md"]);
    git(&repo, &["commit", "-m", "initial"]);
    git(
        &repo,
        &["remote", "add", "origin", origin.to_str().unwrap()],
    );
    git(&repo, &["push", "-u", "origin", "master"]);

    git(&repo, &["checkout", "-b", branch]);
    fs::write(repo.join("badge.rs"), "pub struct Badge;\n").unwrap();
    git(&repo, &["add", "badge.rs"]);
    git(&repo, &["commit", "-m", "expired sign-in badge"]);
    git(&repo, &["push", "-u", "origin", branch]);

    // The remote goes away: every fetch from here on fails.
    fs::remove_dir_all(&origin).unwrap();

    let local = format!("refs/heads/{branch}");
    let probe = tddy_workspace_bins::git_stub::command()
        .args(["rev-parse", "--verify", "--quiet", &local])
        .current_dir(&repo)
        .output()
        .unwrap();
    assert!(
        probe.status.success(),
        "precondition: host must hold the local branch {local}"
    );
    repo
}

/// A session that was asked to work on `selected_branch`, with nothing else to derive a name from.
fn a_session_resuming(base: &Path, selected_branch: &str) -> PathBuf {
    let session_dir = base.join("session");
    fs::create_dir_all(&session_dir).unwrap();
    write_changeset(
        &session_dir,
        &Changeset {
            name: Some("Session attachment storage".into()),
            workflow: Some(ChangesetWorkflow {
                branch_worktree_intent: Some(BranchWorktreeIntent::WorkOnSelectedBranch),
                selected_branch_to_work_on: Some(selected_branch.to_string()),
                ..ChangesetWorkflow::default()
            }),
            ..Changeset::default()
        },
    )
    .unwrap();
    session_dir
}

/// The branch checked out in `worktree`, or `None` when HEAD is detached.
fn checked_out_branch(worktree: &Path) -> Option<String> {
    let out = tddy_workspace_bins::git_stub::command()
        .args(["symbolic-ref", "--quiet", "--short", "HEAD"])
        .current_dir(worktree)
        .output()
        .expect("git symbolic-ref");
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

const UNFETCHED_BRANCH: &str = "fix/expired-sign-in-badge";

#[test]
fn starting_on_a_branch_the_host_never_fetched_checks_it_out() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let base = scratch("checks-out");
    let repo = a_host_that_never_fetched(&base, UNFETCHED_BRANCH);
    let session_dir = a_session_resuming(&base, UNFETCHED_BRANCH);

    // When
    let worktree =
        setup_worktree_for_session_with_integration_base(&repo, &session_dir, "origin/master")
            .expect("a branch origin has must be fetched, not refused as an invalid reference");

    // Then
    let branch = checked_out_branch(&worktree);
    let has_commit = worktree.join("badge.rs").exists();
    let _ = fs::remove_dir_all(&base);
    assert_eq!(branch.as_deref(), Some(UNFETCHED_BRANCH));
    assert!(has_commit, "worktree must hold the branch's pushed commit");
}

#[test]
fn starting_on_an_unfetched_branch_by_its_remote_tracking_name_checks_it_out() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given — the picker form `origin/<branch>`
    let base = scratch("prefixed");
    let repo = a_host_that_never_fetched(&base, UNFETCHED_BRANCH);
    let session_dir = a_session_resuming(&base, &format!("origin/{UNFETCHED_BRANCH}"));

    // When
    let worktree =
        setup_worktree_for_session_with_integration_base(&repo, &session_dir, "origin/master")
            .expect("a branch origin has must be fetched");

    // Then
    let branch = checked_out_branch(&worktree);
    let _ = fs::remove_dir_all(&base);
    assert_eq!(branch.as_deref(), Some(UNFETCHED_BRANCH));
}

#[test]
fn starting_on_an_unfetched_branch_records_that_branch_on_the_changeset() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given — the work item's branch is read from `Changeset.branch`
    let base = scratch("records");
    let repo = a_host_that_never_fetched(&base, UNFETCHED_BRANCH);
    let session_dir = a_session_resuming(&base, UNFETCHED_BRANCH);

    // When
    let _ = setup_worktree_for_session_with_integration_base(&repo, &session_dir, "origin/master");

    // Then
    let recorded = read_changeset(&session_dir).expect("changeset").branch;
    let _ = fs::remove_dir_all(&base);
    assert_eq!(recorded.as_deref(), Some(UNFETCHED_BRANCH));
}

#[test]
fn starting_on_an_unfetched_branch_with_a_chain_base_fetches_it() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given — a stack child starting on a chain base: only that base is fetched today
    // (with no chain base, the default-base resolution runs a whole `git fetch <remote>`)
    let base = scratch("chain-path");
    let repo = a_host_that_never_fetched(&base, UNFETCHED_BRANCH);
    let session_dir = a_session_resuming(&base, UNFETCHED_BRANCH);

    // When
    let worktree = setup_worktree_for_session_with_optional_chain_base(
        &repo,
        &session_dir,
        Some("origin/master"),
    )
    .expect("a branch origin has must be fetched");

    // Then
    let branch = checked_out_branch(&worktree);
    let recorded = read_changeset(&session_dir).expect("changeset").branch;
    let _ = fs::remove_dir_all(&base);
    assert_eq!(branch.as_deref(), Some(UNFETCHED_BRANCH));
    assert_eq!(recorded.as_deref(), Some(UNFETCHED_BRANCH));
}

#[test]
fn starting_on_a_locally_known_branch_survives_a_failed_fetch() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given — the host authored and pushed the branch, but the remote is unreachable now
    let base = scratch("offline");
    let repo = a_host_that_authored_the_branch_but_lost_the_remote(&base, UNFETCHED_BRANCH);
    let session_dir = a_session_resuming(&base, UNFETCHED_BRANCH);

    // When
    let worktree =
        setup_worktree_for_session_with_integration_base(&repo, &session_dir, "origin/master")
            .expect("a failed fetch must not stop a start whose branch resolves locally");

    // Then
    let branch = checked_out_branch(&worktree);
    let has_commit = worktree.join("badge.rs").exists();
    let _ = fs::remove_dir_all(&base);
    assert_eq!(branch.as_deref(), Some(UNFETCHED_BRANCH));
    assert!(has_commit, "worktree must hold the branch's commit");
}

#[test]
fn starting_on_a_branch_that_exists_nowhere_names_the_failed_fetch() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given — the remote is reachable but carries only master
    let base = scratch("nowhere");
    let repo = a_host_that_never_fetched(&base, UNFETCHED_BRANCH);
    let ghost = "fix/branch-on-no-remote";
    let session_dir = a_session_resuming(&base, ghost);

    // When
    let started =
        setup_worktree_for_session_with_integration_base(&repo, &session_dir, "origin/master");

    // Then — the error names the branch, the remote and the fetch that failed
    let error = started.expect_err("a branch on neither the host nor the remote must fail");
    let _ = fs::remove_dir_all(&base);
    assert!(
        error.starts_with(&format!(
            "cannot start on branch {ghost}: it resolves neither locally nor on origin; \
             git fetch origin {ghost} failed:"
        )),
        "error must name the branch, the remote and the failed fetch, got: {error}"
    );
}
