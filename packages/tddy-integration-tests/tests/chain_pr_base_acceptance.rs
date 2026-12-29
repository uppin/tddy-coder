//! Acceptance tests for chain PRs: optional base branch when starting a workflow (PRD Testing Plan).
//!
//! These tests are expected to fail (RED) until:
//! - `changeset.yaml` persists effective and user-selected integration base refs,
//! - `setup_worktree_for_session_with_optional_chain_base` implements `Some(origin/...)` paths,
//! - `validate_chain_pr_integration_base_ref` accepts safe multi-segment refs,
//! - resume reads the persisted base via `resolve_persisted_worktree_integration_base_for_session`.

use std::fs;
use std::path::Path;

use tddy_core::changeset::{read_changeset_on, write_changeset_on, Changeset, ChangesetState};
use tddy_core::workflow::ids::WorkflowState;
use tddy_core::{
    resolve_persisted_worktree_integration_base_for_session,
    setup_worktree_for_session_with_optional_chain_base,
};
use tddy_git_api::api::GitPlumbing as _;

/// A directory of this run's own, removed on drop: runs of one test at once must not share a fixture.
fn temp_dir(label: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("tddy-chain-pr-acc-{label}-"))
        .tempdir()
        .expect("a temporary directory")
}

fn git(repo: &Path, args: &[&str]) {
    let o = tddy_workspace_bins::git_stub::command()
        .args(args)
        .current_dir(repo)
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&o.stderr)
    );
}

/// Single-branch remote `origin/master` fixture (same shape as existing worktree acceptance tests).
fn init_origin_master_repo(repo: &Path) {
    fs::create_dir_all(repo).unwrap();
    git(repo, &["init"]);
    git(repo, &["config", "user.email", "test@test.com"]);
    git(repo, &["config", "user.name", "Test"]);
    fs::write(repo.join("README"), "initial").unwrap();
    git(repo, &["add", "README"]);
    git(repo, &["commit", "-m", "initial"]);
    git(repo, &["branch", "-M", "master"]);
    git(repo, &["remote", "add", "origin", repo.to_str().unwrap()]);
    git(repo, &["push", "-u", "origin", "master"]);
}

/// `origin/master` plus `origin/feature/pr-base` one commit ahead (for merge-base assertions).
fn init_origin_master_and_feature_pr_base(repo: &Path) {
    init_origin_master_repo(repo);
    git(repo, &["checkout", "-b", "feature/pr-base"]);
    fs::write(repo.join("chain.txt"), "pr-base work\n").unwrap();
    git(repo, &["add", "chain.txt"]);
    git(repo, &["commit", "-m", "on pr-base"]);
    git(repo, &["push", "-u", "origin", "feature/pr-base"]);
    git(repo, &["checkout", "master"]);
}

fn session_with_suggestions(name: &str, branch: &str, worktree: &str) -> Changeset {
    Changeset {
        name: Some(name.to_string()),
        initial_prompt: Some("chain pr".to_string()),
        state: ChangesetState {
            current: WorkflowState::new("Planned"),
            ..Changeset::default().state
        },
        branch_suggestion: Some(branch.to_string()),
        worktree_suggestion: Some(worktree.to_string()),
        ..Changeset::default()
    }
}

fn merge_base_is_ancestor(repo: &Path, tip: &str, ancestor: &str) -> bool {
    let o = tddy_workspace_bins::git_stub::command()
        .args(["merge-base", "--is-ancestor", ancestor, tip])
        .current_dir(repo)
        .status()
        .unwrap();
    o.success()
}

/// **worktree_defaults_unchanged_when_base_not_selected** — With no optional base, effective
/// integration base matches default resolution; once implemented, `changeset.yaml` must record the
/// effective ref for observability (same string as `resolve_default_integration_base_ref`).
#[test]
fn chain_pr_worktree_defaults_unchanged_when_base_not_selected() {
    // Given
    let base = temp_dir("defaults-unchanged");
    let repo = base.path().join("repo");
    init_origin_master_repo(&repo);

    let session_dir = base.path().join("plan");
    fs::create_dir_all(&session_dir).unwrap();
    let cs = session_with_suggestions("Chain Default", "feature/chain-def", "feature-chain-def");

    // When
    write_changeset_on(&tddy_fs::DiskFs, &session_dir, &cs).unwrap();
    fs::write(session_dir.join("PRD.md"), "# PRD\n## TODO\n- [ ] x\n").unwrap();

    let expected_base = tddy_git::GitCli
        .resolve_default_integration_base_ref(&tddy_workspace_bins::git_stub::git_program(), &repo)
        .unwrap();

    let path_optional = setup_worktree_for_session_with_optional_chain_base(
        &tddy_workspace_bins::git_stub::git_program(),
        &tddy_git::GitCli,
        &tddy_fs::DiskFs,
        &repo,
        &session_dir,
        None,
    )
    .unwrap();
    let head_opt = tddy_workspace_bins::git_stub::command()
        .args(["rev-parse", "HEAD"])
        .current_dir(&path_optional)
        .output()
        .unwrap();
    let base_rev = tddy_workspace_bins::git_stub::command()
        .args(["rev-parse", &expected_base])
        .current_dir(&repo)
        .output()
        .unwrap();

    // Then
    assert_eq!(
        String::from_utf8_lossy(&head_opt.stdout).trim(),
        String::from_utf8_lossy(&base_rev.stdout).trim(),
        "optional None path must match default integration base tip"
    );

    let yaml = fs::read_to_string(session_dir.join("changeset.yaml")).unwrap();
    assert!(
        yaml.contains("effective_worktree_integration_base_ref:")
            && yaml.contains(&expected_base),
        "PRD observability: changeset must persist effective integration base ref; expected fragment for {:?} in:\n{}",
        expected_base,
        yaml
    );
}

/// **worktree_branches_from_selected_origin_ref** — New worktree branch tip is an ancestor of
/// the chosen `origin/...` ref (here `origin/feature/pr-base`), not only `origin/master`.
#[test]
fn chain_pr_worktree_branches_from_selected_origin_ref() {
    // Given
    let base = temp_dir("branch-from-selected");
    let repo = base.path().join("repo");
    init_origin_master_and_feature_pr_base(&repo);

    let session_dir = base.path().join("plan");
    fs::create_dir_all(&session_dir).unwrap();
    let cs = session_with_suggestions("Chain Child", "feature/chain-child", "feature-chain-child");

    // When
    write_changeset_on(&tddy_fs::DiskFs, &session_dir, &cs).unwrap();
    fs::write(session_dir.join("PRD.md"), "# PRD\n").unwrap();

    let wt = setup_worktree_for_session_with_optional_chain_base(
        &tddy_workspace_bins::git_stub::git_program(),
        &tddy_git::GitCli,
        &tddy_fs::DiskFs,
        &repo,
        &session_dir,
        Some("origin/feature/pr-base"),
    )
    .expect("chain PR worktree must be created from the selected origin ref");

    let head = tddy_workspace_bins::git_stub::command()
        .args(["rev-parse", "HEAD"])
        .current_dir(&wt)
        .output()
        .unwrap();
    let head_s = String::from_utf8_lossy(&head.stdout).trim().to_string();
    let pr_base = tddy_workspace_bins::git_stub::command()
        .args(["rev-parse", "origin/feature/pr-base"])
        .current_dir(&repo)
        .output()
        .unwrap();
    let pr_base_s = String::from_utf8_lossy(&pr_base.stdout).trim().to_string();

    // Then
    assert_eq!(
        head_s, pr_base_s,
        "worktree HEAD must equal the selected remote-tracking ref"
    );
    assert!(
        merge_base_is_ancestor(&repo, &head_s, "origin/master"),
        "selected base should still descend from master"
    );
}

/// **changeset_persists_worktree_base_choice** — User-selected base is written to `changeset.yaml`.
#[test]
fn chain_pr_changeset_persists_worktree_base_choice() {
    // Given
    let base = temp_dir("persist-choice");
    let repo = base.path().join("repo");
    init_origin_master_and_feature_pr_base(&repo);

    let session_dir = base.path().join("plan");
    fs::create_dir_all(&session_dir).unwrap();
    let cs = session_with_suggestions("Persist", "feature/persist", "feature-persist");

    // When
    write_changeset_on(&tddy_fs::DiskFs, &session_dir, &cs).unwrap();
    fs::write(session_dir.join("PRD.md"), "# PRD\n").unwrap();

    setup_worktree_for_session_with_optional_chain_base(
        &tddy_workspace_bins::git_stub::git_program(),
        &tddy_git::GitCli,
        &tddy_fs::DiskFs,
        &repo,
        &session_dir,
        Some("origin/feature/pr-base"),
    )
    .expect("setup with chain base must succeed");

    let yaml = fs::read_to_string(session_dir.join("changeset.yaml")).unwrap();

    // Then
    assert!(
        yaml.contains("worktree_integration_base_ref:") && yaml.contains("origin/feature/pr-base"),
        "changeset must persist canonical user-selected base ref; got:\n{}",
        yaml
    );

    let cs_after = read_changeset_on(&tddy_fs::DiskFs, &session_dir).unwrap();
    assert!(
        cs_after.worktree.is_some() && cs_after.branch.is_some(),
        "worktree setup must populate changeset worktree and branch"
    );
}

/// **invalid_base_ref_rejected** — Multi-segment refs must be accepted when safe; empty rejected.
#[test]
fn chain_pr_invalid_base_ref_rejected() {
    // Given

    // Then
    assert!(
        tddy_git_api::api::validate_chain_pr_integration_base_ref("origin/feature/foo").is_ok(),
        "chain PRs require multi-segment origin refs"
    );
    assert!(
        tddy_git_api::api::validate_chain_pr_integration_base_ref("").is_err(),
        "empty ref must be rejected"
    );
}

/// **resume_uses_persisted_base** — Resume must not silently fall back to default main when a chain base was stored.
#[test]
fn chain_pr_resume_uses_persisted_base() {
    // Given
    let base = temp_dir("resume-base");
    let repo = base.path().join("repo");
    init_origin_master_and_feature_pr_base(&repo);

    let session_dir = base.path().join("plan");
    fs::create_dir_all(&session_dir).unwrap();
    let mut cs = session_with_suggestions("Resume", "feature/resume", "feature-resume");
    cs.effective_worktree_integration_base_ref = Some("origin/feature/pr-base".to_string());
    cs.worktree_integration_base_ref = Some("origin/feature/pr-base".to_string());

    // When
    write_changeset_on(&tddy_fs::DiskFs, &session_dir, &cs).unwrap();
    fs::write(session_dir.join("PRD.md"), "# PRD\n").unwrap();

    let resolved = resolve_persisted_worktree_integration_base_for_session(
        &tddy_workspace_bins::git_stub::git_program(),
        &tddy_git::GitCli,
        &tddy_fs::DiskFs,
        &session_dir,
        &repo,
    )
    .expect("resume must resolve persisted integration base");
    let default = tddy_git::GitCli
        .resolve_default_integration_base_ref(&tddy_workspace_bins::git_stub::git_program(), &repo)
        .unwrap();

    // Then
    assert_ne!(
        resolved, default,
        "after persisting a chain base, resume must not equal bare default resolution"
    );
}
