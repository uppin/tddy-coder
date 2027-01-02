//! Acceptance tests for worktree-per-workflow feature.
//!
//! These tests verify that:
//! - Worktrees are created from origin/master after plan approval
//! - changeset.yaml is updated with worktree, branch, repo_path
//! - Context header includes repo_dir
//! - Activity log shows worktree path
//! - Fetch failure propagates error

use std::fs;
use std::path::PathBuf;

use tddy_core::changeset::{read_changeset_on, write_changeset_on, Changeset, ChangesetState};
use tddy_core::setup_worktree_for_session;
use tddy_core::workflow::ids::WorkflowState;
use tddy_git_api::api::GitPlumbing as _;
use tddy_workflow_recipes::context_header::{build_context_header_on, prepend_context_header};

/// A directory of this run's own, removed on drop: runs of one test at once must not share a fixture.
fn temp_dir(label: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("tddy-worktree-acc-{label}-"))
        .tempdir()
        .expect("a temporary directory")
}

/// setup_worktree_for_session creates worktree from origin/master and updates changeset.
#[test]
fn setup_worktree_for_session_creates_from_origin_master_and_updates_changeset() {
    let base = temp_dir("setup-session");
    let repo = base.path().join("repo");
    fs::create_dir_all(&repo).unwrap();

    // Init git repo with a commit and origin/master
    tddy_workspace_bins::git_stub::command()
        .args(["init"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["config", "user.email", "test@test.com"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["config", "user.name", "Test"])
        .current_dir(&repo)
        .output()
        .unwrap();
    fs::write(repo.join("README"), "initial").unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["add", "README"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["commit", "-m", "initial"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["branch", "-M", "master"])
        .current_dir(&repo)
        .output()
        .unwrap();
    // Add origin as local ref so fetch works
    tddy_workspace_bins::git_stub::command()
        .args(["remote", "add", "origin", repo.to_str().unwrap()])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["push", "-u", "origin", "master"])
        .current_dir(&repo)
        .output()
        .unwrap();

    let session_dir = base.path().join("plan");
    fs::create_dir_all(&session_dir).unwrap();
    let cs = Changeset {
        name: Some("Auth Feature".to_string()),
        initial_prompt: Some("add auth".to_string()),
        state: ChangesetState {
            current: WorkflowState::new("Planned"),
            ..Changeset::default().state
        },
        branch_suggestion: Some("feature/auth".to_string()),
        worktree_suggestion: Some("feature-auth".to_string()),
        ..Changeset::default()
    };
    write_changeset_on(&tddy_fs::DiskFs, &session_dir, &cs).unwrap();

    // PRD from plan output
    let prd = r#"# Auth Feature
## TODO
- [ ] Implement
"#;
    fs::write(session_dir.join("PRD.md"), prd).unwrap();

    let result = setup_worktree_for_session(
        &tddy_workspace_bins::git_stub::git_program(),
        &tddy_git::GitCli,
        &tddy_fs::DiskFs,
        &repo,
        &session_dir,
    );
    assert!(
        result.is_ok(),
        "setup_worktree_for_session should succeed: {:?}",
        result.err()
    );
    let worktree_path = result.unwrap();

    assert!(
        worktree_path.exists(),
        "worktree dir should exist: {}",
        worktree_path.display()
    );
    assert!(
        worktree_path.to_string_lossy().contains("worktree")
            || worktree_path.to_string_lossy().contains(".worktrees"),
        "worktree path should be under .worktrees"
    );

    let cs_after = read_changeset_on(&tddy_fs::DiskFs, &session_dir).unwrap();
    assert!(
        cs_after.worktree.is_some(),
        "changeset should have worktree path"
    );
    assert_eq!(
        cs_after.worktree.as_ref().unwrap(),
        &worktree_path.to_string_lossy()
    );
    assert!(cs_after.branch.is_some(), "changeset should have branch");
    assert!(
        cs_after.repo_path.is_some(),
        "changeset should have repo_path"
    );
    assert_eq!(
        cs_after.repo_path.as_ref().unwrap(),
        &worktree_path.to_string_lossy()
    );
}

/// build_context_header includes repo_dir when provided.
#[test]
fn context_header_includes_repo_dir() {
    let dir = temp_dir("ctx-repo-dir");
    fs::write(dir.path().join("PRD.md"), "# PRD").unwrap();
    let repo_dir = dir.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();

    let header = build_context_header_on(
        &tddy_fs::DiskFs,
        Some(dir.path()),
        Some(&repo_dir),
        &["PRD.md"],
    );

    assert!(
        !header.is_empty(),
        "header should not be empty when session_dir has artifacts"
    );
    assert!(
        header.contains("repo_dir:"),
        "header must include repo_dir line, got:\n{}",
        header
    );
    let repo_line = header.lines().find(|l| l.starts_with("repo_dir:")).unwrap();
    let path_str = repo_line.trim_start_matches("repo_dir:").trim();
    assert!(
        std::path::Path::new(path_str).is_absolute(),
        "repo_dir path must be absolute: {}",
        path_str
    );
}

/// prepend_context_header includes repo_dir in output when provided.
#[test]
fn prepend_context_header_includes_repo_dir() {
    let dir = temp_dir("prepend-repo-dir");
    fs::write(dir.path().join("PRD.md"), "# PRD").unwrap();
    let repo_dir = dir.path().join("repo");
    fs::create_dir_all(&repo_dir).unwrap();

    let prompt = prepend_context_header(
        &tddy_fs::DiskFs,
        "Hello".to_string(),
        Some(dir.path()),
        Some(&repo_dir),
        &["PRD.md"],
    );

    assert!(prompt.contains("<context-reminder>"));
    assert!(prompt.contains("repo_dir:"));
    assert!(prompt.contains("Hello"));
}

/// setup_worktree_for_session retries with suffixed branch/worktree names when branch exists.
#[test]
fn setup_worktree_retries_with_suffix_when_branch_name_conflicts() {
    let base = temp_dir("retry-suffix");
    let repo = base.path().join("repo");
    fs::create_dir_all(&repo).unwrap();

    tddy_workspace_bins::git_stub::command()
        .args(["init"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["config", "user.email", "test@test.com"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["config", "user.name", "Test"])
        .current_dir(&repo)
        .output()
        .unwrap();
    fs::write(repo.join("README"), "initial").unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["add", "README"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["commit", "-m", "initial"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["branch", "-M", "master"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["remote", "add", "origin", repo.to_str().unwrap()])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["push", "-u", "origin", "master"])
        .current_dir(&repo)
        .output()
        .unwrap();

    // Pre-create the branch so it conflicts with the worktree suggestion
    tddy_workspace_bins::git_stub::command()
        .args(["branch", "feature/auth"])
        .current_dir(&repo)
        .output()
        .unwrap();

    let session_dir = base.path().join("plan");
    fs::create_dir_all(&session_dir).unwrap();
    let cs = Changeset {
        name: Some("Auth Feature".to_string()),
        initial_prompt: Some("add auth".to_string()),
        state: ChangesetState {
            current: WorkflowState::new("Planned"),
            ..Changeset::default().state
        },
        branch_suggestion: Some("feature/auth".to_string()),
        worktree_suggestion: Some("feature-auth".to_string()),
        ..Changeset::default()
    };
    write_changeset_on(&tddy_fs::DiskFs, &session_dir, &cs).unwrap();
    fs::write(session_dir.join("PRD.md"), "# PRD\n## TODO\n- [ ] Do").unwrap();

    let result = setup_worktree_for_session(
        &tddy_workspace_bins::git_stub::git_program(),
        &tddy_git::GitCli,
        &tddy_fs::DiskFs,
        &repo,
        &session_dir,
    );
    assert!(
        result.is_ok(),
        "setup_worktree_for_session should retry with a suffix when branch exists, got: {:?}",
        result.err()
    );
    let worktree_path = result.unwrap();
    assert!(worktree_path.exists());

    let cs_after = read_changeset_on(&tddy_fs::DiskFs, &session_dir).unwrap();
    let branch = cs_after.branch.as_deref().unwrap();
    assert!(
        branch.starts_with("feature/auth-"),
        "branch should have a numeric suffix, got: {}",
        branch
    );
}

/// create_worktree with start_point creates branch from origin/master.
#[test]
fn create_worktree_branches_from_origin_master_when_start_point_given() {
    let base = temp_dir("create-start-point");
    let repo = base.path().join("repo");
    fs::create_dir_all(&repo).unwrap();

    tddy_workspace_bins::git_stub::command()
        .args(["init"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["config", "user.email", "test@test.com"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["config", "user.name", "Test"])
        .current_dir(&repo)
        .output()
        .unwrap();
    fs::write(repo.join("f"), "x").unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["add", "f"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["commit", "-m", "c1"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["branch", "-M", "master"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["remote", "add", "origin", repo.to_str().unwrap()])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["push", "-u", "origin", "master"])
        .current_dir(&repo)
        .output()
        .unwrap();

    let result = tddy_git::GitCli.create_worktree_on(
        &tddy_workspace_bins::git_stub::git_program(),
        &tddy_fs::DiskFs,
        &repo,
        "feature-x",
        "feature/x",
        Some("origin/master"),
    );
    assert!(
        result.is_ok(),
        "create_worktree should succeed: {:?}",
        result.err()
    );
    let wt = result.unwrap();
    assert!(wt.exists());

    // Verify the worktree's HEAD matches origin/master
    let rev = tddy_workspace_bins::git_stub::command()
        .args(["rev-parse", "HEAD"])
        .current_dir(&wt)
        .output()
        .unwrap();
    let origin_master = tddy_workspace_bins::git_stub::command()
        .args(["rev-parse", "origin/master"])
        .current_dir(&repo)
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&rev.stdout),
        String::from_utf8_lossy(&origin_master.stdout),
        "worktree HEAD should match origin/master"
    );
}

/// When the project's integration base ref is `origin/main` (remote default branch `main`),
/// the new worktree's HEAD must match `git rev-parse origin/main` in the main repo after fetch.
#[test]
fn worktree_uses_configured_project_base_ref() {
    let base = temp_dir("configured-base-ref");
    let repo = base.path().join("repo");
    fs::create_dir_all(&repo).unwrap();

    tddy_workspace_bins::git_stub::command()
        .args(["init"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["config", "user.email", "test@test.com"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["config", "user.name", "Test"])
        .current_dir(&repo)
        .output()
        .unwrap();
    fs::write(repo.join("README"), "initial").unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["add", "README"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["commit", "-m", "initial"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["branch", "-M", "main"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["remote", "add", "origin", repo.to_str().unwrap()])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["push", "-u", "origin", "main"])
        .current_dir(&repo)
        .output()
        .unwrap();

    let session_dir = base.path().join("plan");
    fs::create_dir_all(&session_dir).unwrap();
    let cs = Changeset {
        name: Some("Main Default Branch".to_string()),
        initial_prompt: Some("feature".to_string()),
        state: ChangesetState {
            current: WorkflowState::new("Planned"),
            ..Changeset::default().state
        },
        branch_suggestion: Some("feature/main-default".to_string()),
        worktree_suggestion: Some("feature-main-default".to_string()),
        ..Changeset::default()
    };
    write_changeset_on(&tddy_fs::DiskFs, &session_dir, &cs).unwrap();
    fs::write(session_dir.join("PRD.md"), "# PRD\n## TODO\n- [ ] Do").unwrap();

    let result = setup_worktree_for_session(
        &tddy_workspace_bins::git_stub::git_program(),
        &tddy_git::GitCli,
        &tddy_fs::DiskFs,
        &repo,
        &session_dir,
    );
    assert!(
        result.is_ok(),
        "worktree setup must fetch and create from the project's integration base (origin/main); got {:?}",
        result.err()
    );
    let worktree_path = result.unwrap();

    let head = tddy_workspace_bins::git_stub::command()
        .args(["rev-parse", "HEAD"])
        .current_dir(&worktree_path)
        .output()
        .unwrap();
    let origin_main = tddy_workspace_bins::git_stub::command()
        .args(["rev-parse", "origin/main"])
        .current_dir(&repo)
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&head.stdout).trim(),
        String::from_utf8_lossy(&origin_main.stdout).trim(),
        "worktree HEAD must equal origin/main for a project whose integration base is origin/main"
    );
}

// ---------------------------------------------------------------------------
// first_free_suffixed_branch_name — the read-only naming rule behind the
// `suggested_branch_name` a refused session creation reports.
// PRD: docs/ft/daemon/session-branch-conflict.md
// ---------------------------------------------------------------------------

/// A git repo on `master` with one commit, holding exactly `branches` besides `master`.
fn a_repo_holding_branches(label: &str, branches: &[&str]) -> (tempfile::TempDir, PathBuf) {
    let base = temp_dir(label);
    let repo = base.path().join("repo");
    fs::create_dir_all(&repo).unwrap();
    for args in [
        vec!["init", "--initial-branch=master"],
        vec!["config", "user.email", "test@test.com"],
        vec!["config", "user.name", "Test"],
        vec!["commit", "--allow-empty", "-m", "initial"],
    ] {
        let out = tddy_workspace_bins::git_stub::command()
            .args(&args)
            .current_dir(&repo)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {} failed", args.join(" "));
    }
    for branch in branches {
        let out = tddy_workspace_bins::git_stub::command()
            .args(["branch", branch])
            .current_dir(&repo)
            .output()
            .unwrap();
        assert!(out.status.success(), "git branch {branch} failed");
    }
    (base, repo)
}

fn local_branches(repo: &std::path::Path) -> Vec<String> {
    let out = tddy_workspace_bins::git_stub::command()
        .args(["for-each-ref", "--format=%(refname:short)", "refs/heads"])
        .current_dir(repo)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| l.trim().to_string())
        .collect()
}

#[test]
fn first_free_suffixed_branch_name_starts_at_one_when_no_suffix_is_taken() {
    // Given — only the requested branch itself exists
    let (_fixture, repo) = a_repo_holding_branches("first-free-suffix", &["feat/auth"]);

    // When
    let suggestion = tddy_git::GitCli.first_free_suffixed_branch_name(
        &tddy_workspace_bins::git_stub::git_program(),
        &repo,
        "feat/auth",
    );

    // Then — the same name create_worktree_with_retry would reach first
    assert_eq!(suggestion, "feat/auth-1");
}

#[test]
fn first_free_suffixed_branch_name_skips_suffixes_already_taken() {
    // Given — the first two suffixes are gone, so a suggestion of either would be unusable
    let (_fixture, repo) = a_repo_holding_branches(
        "skip-taken-suffixes",
        &["feat/auth", "feat/auth-1", "feat/auth-2"],
    );

    // When
    let suggestion = tddy_git::GitCli.first_free_suffixed_branch_name(
        &tddy_workspace_bins::git_stub::git_program(),
        &repo,
        "feat/auth",
    );

    // Then
    assert_eq!(suggestion, "feat/auth-3");
}

#[test]
fn first_free_suffixed_branch_name_creates_no_branch_or_worktree() {
    // Given
    let (_fixture, repo) = a_repo_holding_branches("suffix-creates-nothing", &["feat/auth"]);

    // When
    let _ = tddy_git::GitCli.first_free_suffixed_branch_name(
        &tddy_workspace_bins::git_stub::git_program(),
        &repo,
        "feat/auth",
    );

    // Then — the suggestion is only a name; claiming it is the caller's next request
    assert_eq!(
        local_branches(&repo),
        vec!["feat/auth".to_string(), "master".to_string()]
    );
    assert!(
        !tddy_git_api::api::worktree_dir(&repo).exists(),
        "computing a name must not create the worktrees directory"
    );
}
