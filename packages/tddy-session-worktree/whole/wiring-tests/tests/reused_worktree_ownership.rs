//! What a start records about a worktree it did not cut. A worktree the setup reused — one the
//! branch was already checked out in — is recorded as where the session runs, never as the
//! session's own: `records_its_own_worktree` (`tddy-session-activity`) reads `Changeset.worktree`
//! as "the daemon cut this for the session", and every teardown that trusts it — a cancelled
//! start's undo, a delete — force-removes what it names. A reused checkout holds work the daemon
//! did not create, so claiming it destroys that work.

use std::fs;
use std::path::{Path, PathBuf};
use tddy_workspace_bins::git_stub::git_program;

use tddy_changeset_api::api::changeset::Changeset;
use tddy_changeset_api::api::store::{read_changeset_on, write_changeset_on};
use tddy_session_worktree::worktree::{
    setup_worktree_for_session_with_integration_base,
    setup_worktree_for_session_with_optional_chain_base,
};

fn scratch(label: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("tddy-wt-reuse-{}-{}", label, std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).expect("scratch dir");
    base.canonicalize().unwrap_or(base)
}

fn a_repo_with_trunk_main(repo: &Path) {
    run(repo, &["init"]);
    run(repo, &["config", "user.email", "ada@example.com"]);
    run(repo, &["config", "user.name", "Ada"]);
    fs::write(repo.join("README.md"), "# qape\n").expect("the trunk file");
    run(repo, &["add", "README.md"]);
    run(repo, &["commit", "-m", "trunk"]);
    run(repo, &["branch", "-M", "main"]);
    run(
        repo,
        &[
            "remote",
            "add",
            "origin",
            repo.to_str().expect("utf-8 repo"),
        ],
    );
    run(repo, &["push", "-u", "origin", "main"]);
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

/// The branch `feature/oauth` checked out in its own worktree, holding an uncommitted file the
/// branch's session has not committed yet.
fn an_existing_worktree_holding_uncommitted_work(repo: &Path, worktree: &Path) {
    run(
        repo,
        &[
            "worktree",
            "add",
            worktree.to_str().expect("utf-8 worktree"),
            "-b",
            "feature/oauth",
            "main",
        ],
    );
    fs::write(
        worktree.join("notes.md"),
        "# Uncommitted notes\nthe work the branch's session has not committed\n",
    )
    .expect("the uncommitted file");
}

/// A start on `work_on_selected_branch`, its changeset as the start wrote it before its worktree
/// was set up.
fn a_start_on_the_selected_branch(session_dir: &Path) {
    write_changeset_on(
        &tddy_fs_testing::DiskFs,
        session_dir,
        &Changeset {
            name: Some("OAuth sign-in".into()),
            worktree_suggestion: Some("oauth-would-be-cut-here".into()),
            ..Default::default()
        },
    )
    .expect("the start's changeset");
    let path = session_dir.join("changeset.yaml");
    let mut raw = fs::read_to_string(&path).expect("the changeset reads");
    raw.push_str(
        "workflow:\n  branch_worktree_intent: work_on_selected_branch\n  selected_branch_to_work_on: feature/oauth\n",
    );
    fs::write(&path, raw).expect("the workflow is appended");
}

fn a_start_on_a_new_branch_from_base(session_dir: &Path) {
    write_changeset_on(
        &tddy_fs_testing::DiskFs,
        session_dir,
        &Changeset {
            name: Some("OAuth sign-in".into()),
            worktree_suggestion: Some("oauth-new-branch".into()),
            ..Default::default()
        },
    )
    .expect("the start's changeset");
    let path = session_dir.join("changeset.yaml");
    let mut raw = fs::read_to_string(&path).expect("the changeset reads");
    raw.push_str(
        "workflow:\n  branch_worktree_intent: new_branch_from_base\n  new_branch_name: feature/oauth-2\n  selected_integration_base_ref: origin/main\n",
    );
    fs::write(&path, raw).expect("the workflow is appended");
}

#[test]
fn a_start_reusing_an_existing_worktree_records_no_worktree_of_its_own() {
    // Given — the branch already checked out in a worktree holding uncommitted work
    let base = scratch("integration-base");
    let repo = base.join("repo");
    fs::create_dir_all(&repo).expect("repo dir");
    a_repo_with_trunk_main(&repo);
    let existing = repo.join(".worktrees").join("oauth-owner");
    an_existing_worktree_holding_uncommitted_work(&repo, &existing);
    let session_dir = base.join("session");
    fs::create_dir_all(&session_dir).expect("session dir");
    a_start_on_the_selected_branch(&session_dir);

    // When the start's worktree is set up
    let placed = setup_worktree_for_session_with_integration_base(
        &git_program(),
        &tddy_git::GitCli,
        &tddy_fs_testing::DiskFs,
        &repo,
        &session_dir,
        "origin/main",
    )
    .expect("the start reuses the worktree the branch is checked out in");

    // Then the session runs in the reused worktree, and claims none of it
    assert_eq!(
        placed.canonicalize().expect("the placement resolves"),
        existing.canonicalize().expect("the fixture resolves"),
        "the session is placed in the worktree the branch is checked out in"
    );
    let cs =
        read_changeset_on(&tddy_fs_testing::DiskFs, &session_dir).expect("the changeset reads");
    assert_eq!(
        cs.worktree, None,
        "a reused worktree is never recorded as the session's own — a teardown that trusts the \
         record would force-remove the uncommitted work it holds"
    );
    assert_eq!(
        cs.repo_path.as_deref(),
        Some(existing.to_string_lossy().as_ref()),
        "the reused worktree is still where the session runs"
    );
    assert_eq!(
        cs.branch.as_deref(),
        Some("feature/oauth"),
        "the branch the session works on is still recorded"
    );
    assert!(
        existing.join("notes.md").exists(),
        "the uncommitted file survives the start"
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn a_start_on_the_chain_base_path_reusing_an_existing_worktree_records_no_worktree_of_its_own() {
    // Given — the same reused worktree, reached through the chain-base entrypoint
    let base = scratch("chain-base");
    let repo = base.join("repo");
    fs::create_dir_all(&repo).expect("repo dir");
    a_repo_with_trunk_main(&repo);
    let existing = repo.join(".worktrees").join("oauth-chain-owner");
    an_existing_worktree_holding_uncommitted_work(&repo, &existing);
    let session_dir = base.join("session");
    fs::create_dir_all(&session_dir).expect("session dir");
    a_start_on_the_selected_branch(&session_dir);

    // When the start's worktree is set up with no chain base named
    let placed = setup_worktree_for_session_with_optional_chain_base(
        &git_program(),
        &tddy_git::GitCli,
        &tddy_fs_testing::DiskFs,
        &repo,
        &session_dir,
        None,
    )
    .expect("the start reuses the worktree the branch is checked out in");

    // Then the session runs in the reused worktree, and claims none of it
    assert_eq!(
        placed.canonicalize().expect("the placement resolves"),
        existing.canonicalize().expect("the fixture resolves"),
        "the chain-base entrypoint places the session in the worktree the branch is checked out in"
    );
    let cs =
        read_changeset_on(&tddy_fs_testing::DiskFs, &session_dir).expect("the changeset reads");
    assert_eq!(
        cs.worktree, None,
        "a reused worktree is never recorded as the session's own"
    );
    assert_eq!(
        cs.repo_path.as_deref(),
        Some(existing.to_string_lossy().as_ref()),
        "the reused worktree is still where the session runs"
    );
    assert!(
        existing.join("notes.md").exists(),
        "the uncommitted file survives the start"
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn a_worktree_the_setup_cuts_is_recorded_as_the_sessions_own() {
    // Given — a start on a new branch from the base, whose worktree the setup cuts itself
    let base = scratch("cut-control");
    let repo = base.join("repo");
    fs::create_dir_all(&repo).expect("repo dir");
    a_repo_with_trunk_main(&repo);
    let session_dir = base.join("session");
    fs::create_dir_all(&session_dir).expect("session dir");
    a_start_on_a_new_branch_from_base(&session_dir);

    // When the start's worktree is set up
    let cut = setup_worktree_for_session_with_integration_base(
        &git_program(),
        &tddy_git::GitCli,
        &tddy_fs_testing::DiskFs,
        &repo,
        &session_dir,
        "origin/main",
    )
    .expect("the setup cuts the new branch's worktree");

    // Then the worktree the daemon cut is the session's own, as before
    let cs =
        read_changeset_on(&tddy_fs_testing::DiskFs, &session_dir).expect("the changeset reads");
    assert_eq!(
        cs.worktree.as_deref(),
        Some(cut.to_string_lossy().as_ref()),
        "a worktree the setup cut is recorded as the session's own"
    );

    let _ = fs::remove_dir_all(&base);
}
