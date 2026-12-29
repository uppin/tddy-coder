//! Worktree setup over real git: the suites that were `worktree.rs`'s in-crate tests, moved to
//! the wiring tests when the crate took git through the `GitPlumbing` port (they need the real
//! `GitCli`, which the crate itself may not name).

use std::fs;
use tddy_changeset_api::api::changeset::Changeset;
use tddy_changeset_api::api::store::write_changeset_on;
use tddy_git_api::api::GitPlumbing as _;
use tddy_session_worktree::resolve_persisted_worktree_integration_base_for_session;
use tddy_session_worktree::worktree::setup_worktree_for_session_with_integration_base;
use tddy_workspace_bins::git_stub::git_program;

/// `fetch_integration_base` runs `git fetch origin <branch>` for a valid remote-tracking ref.
#[test]
fn fetch_integration_base_succeeds_for_valid_origin_main_red() {
    let base = std::env::temp_dir().join("tddy-core-fetch-int-base-green");
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    let repo = base.join("repo");
    fs::create_dir_all(&repo).unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["init"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["config", "user.email", "t@t.com"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["config", "user.name", "T"])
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
        .args(["commit", "-m", "c"])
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

    assert!(
        tddy_git::GitCli
            .fetch_integration_base(&git_program(), &repo, "origin/main")
            .is_ok(),
        "fetch_integration_base must succeed for a valid repo and ref"
    );
}

/// RED: session setup with explicit `origin/main` must complete worktree creation (skeleton returns Err).
#[test]
fn setup_worktree_with_integration_base_completes_red() {
    let base = std::env::temp_dir().join("tddy-core-setup-int-base-red");
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    let repo = base.join("repo");
    fs::create_dir_all(&repo).unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["init"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["config", "user.email", "t@t.com"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["config", "user.name", "T"])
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
        .args(["commit", "-m", "c"])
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

    let session_dir = base.join("sess");
    fs::create_dir_all(&session_dir).unwrap();
    let cs = Changeset {
        name: Some("n".to_string()),
        branch_suggestion: Some("feature/x".to_string()),
        worktree_suggestion: Some("feature-x".to_string()),
        ..Default::default()
    };
    write_changeset_on(&tddy_fs_testing::DiskFs, &session_dir, &cs).unwrap();

    let r = setup_worktree_for_session_with_integration_base(
        &git_program(),
        &tddy_git::GitCli,
        &tddy_fs_testing::DiskFs,
        &repo,
        &session_dir,
        "origin/main",
    );
    assert!(
        r.is_ok(),
        "GREEN: must create worktree from origin/main; got {:?}",
        r.err()
    );
}

/// RED: chain-PR validation and resume helpers (must fail until Green implements behavior).

/// Lower-level RED: multi-segment `origin/feature/foo` must validate once rules land.
#[test]
fn chain_pr_validate_accepts_multi_segment_origin_ref_red() {
    let r = tddy_git_api::api::validate_chain_pr_integration_base_ref("origin/feature/foo");
    assert!(
        r.is_ok(),
        "expected validate_chain_pr_integration_base_ref to accept safe multi-segment refs; got {:?}",
        r
    );
}

/// Lower-level RED: empty ref rejected with controlled error (distinct from \"not implemented\").
#[test]
fn chain_pr_validate_rejects_empty_red() {
    let r = tddy_git_api::api::validate_chain_pr_integration_base_ref("");
    assert!(r.is_err(), "expected empty ref to be rejected; got {:?}", r);
    let msg = r.unwrap_err();
    assert!(
        !msg.contains("not implemented"),
        "empty ref should fail with a real validation error, not stub; got {:?}",
        msg
    );
}

/// Lower-level regression: resolve must read persisted `changeset.yaml` and return stored effective ref.
#[test]
fn chain_pr_resolve_persisted_reads_changeset_red() {
    let base = std::env::temp_dir().join("tddy-core-chain-pr-resolve-red");
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    let repo = base.join("repo");
    fs::create_dir_all(&repo).unwrap();
    let session_dir = base.join("session");
    fs::create_dir_all(&session_dir).unwrap();

    let cs = Changeset {
        effective_worktree_integration_base_ref: Some("origin/feature/pr-base".to_string()),
        worktree_integration_base_ref: Some("origin/feature/pr-base".to_string()),
        ..Default::default()
    };
    write_changeset_on(&tddy_fs_testing::DiskFs, &session_dir, &cs).unwrap();

    let resolved = resolve_persisted_worktree_integration_base_for_session(
        &git_program(),
        &tddy_git::GitCli,
        &tddy_fs_testing::DiskFs,
        &session_dir,
        &repo,
    );
    assert!(
        resolved.is_ok(),
        "expected resolve to return persisted base; got {:?}",
        resolved
    );
    assert_eq!(
        resolved.unwrap(),
        "origin/feature/pr-base",
        "resume must return the canonical persisted effective ref"
    );

    let _ = fs::remove_dir_all(&base);
}
