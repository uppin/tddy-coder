//! Regression: bugfix `reproduce` must run [`ensure_worktree_for_session`] (same as TDD acceptance-tests)
//! so `worktree_dir` is set and a git worktree exists when the analyze step has populated branch/worktree names.
//!
//! When a linked worktree already exists at the same tip as `branch_suggestion`, reproduce must bind
//! that path instead of adding another worktree that only matches `worktree_suggestion`.

use std::fs;
use std::path::PathBuf;

use tddy_core::changeset::{read_changeset_on, write_changeset_on, Changeset, ChangesetState};
use tddy_core::workflow::context::Context;
use tddy_core::workflow::hooks::RunnerHooks;
use tddy_core::workflow::ids::WorkflowState;
use tddy_workflow_recipes::bugfix::BugfixWorkflowHooks;

fn temp_dir(label: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("bugfix-repro-wt-{}-{}", label, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn bugfix_reproduce_stub_sets_worktree_dir_from_output_dir() {
    // Given
    let base = temp_dir("stub");
    let session_dir = base.join("session");
    fs::create_dir_all(&session_dir).unwrap();
    let cs = Changeset {
        recipe: Some("bugfix".to_string()),
        branch_suggestion: Some("bugfix/example".into()),
        worktree_suggestion: Some("bugfix-example".into()),
        state: ChangesetState {
            current: WorkflowState::new("Reproducing"),
            ..Changeset::default().state
        },
        ..Default::default()
    };
    write_changeset_on(&tddy_fs_testing::DiskFs, &session_dir, &cs).unwrap();
    let hooks = BugfixWorkflowHooks::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            tddy_fs_testing::disk_fs(),
        ),
        None,
        tddy_fs_testing::disk_fs(),
    );
    let ctx = Context::new();
    ctx.set_sync("session_dir", session_dir.clone());
    ctx.set_sync("output_dir", base.clone());
    ctx.set_sync("backend_name", "stub".to_string());

    // When
    hooks
        .before_task("reproduce", &ctx)
        .expect("reproduce before_task should succeed with stub backend");

    // Then
    let wt: PathBuf = ctx
        .get_sync("worktree_dir")
        .expect("reproduce hook must set worktree_dir (stub uses output_dir)");
    assert_eq!(wt, base);
}

#[test]
fn bugfix_reproduce_creates_git_worktree_when_backend_not_stub() {
    // Given
    let base = temp_dir("git");
    let repo = base.join("repo");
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
    let session_dir = base.join("plan");
    fs::create_dir_all(&session_dir).unwrap();
    let cs = Changeset {
        recipe: Some("bugfix".to_string()),
        branch_suggestion: Some("bugfix/repro-wt".into()),
        worktree_suggestion: Some("bugfix-repro-wt".into()),
        state: ChangesetState {
            current: WorkflowState::new("Reproducing"),
            ..Changeset::default().state
        },
        ..Default::default()
    };
    write_changeset_on(&tddy_fs_testing::DiskFs, &session_dir, &cs).unwrap();
    let hooks = BugfixWorkflowHooks::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            tddy_fs_testing::disk_fs(),
        ),
        None,
        tddy_fs_testing::disk_fs(),
    );
    let ctx = Context::new();
    ctx.set_sync("session_dir", session_dir.clone());
    ctx.set_sync("output_dir", repo.clone());
    ctx.set_sync("backend_name", "claude".to_string());

    // When
    hooks
        .before_task("reproduce", &ctx)
        .expect("reproduce before_task should create worktree");

    // Then
    let wt: PathBuf = ctx
        .get_sync("worktree_dir")
        .expect("reproduce hook must set worktree_dir");
    assert!(wt.exists(), "worktree path should exist: {}", wt.display());
    let cs_after =
        read_changeset_on(&tddy_fs_testing::DiskFs, &session_dir).expect("read changeset");
    assert!(
        cs_after.worktree.is_some(),
        "changeset should persist worktree path after setup"
    );
}

#[test]
fn bugfix_reproduce_reuses_existing_linked_worktree_when_branch_tip_matches_suggestion() {
    // Given
    let base = temp_dir("reuse-existing");
    let repo = base.join("repo");
    fs::create_dir_all(&repo).unwrap();

    tddy_workspace_bins::git_stub::command()
        .args(["init"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["config", "user.email", "bf@e.com"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["config", "user.name", "bf"])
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

    tddy_workspace_bins::git_stub::command()
        .args(["checkout", "-b", "bugfix/reuse-existing"])
        .current_dir(&repo)
        .output()
        .unwrap();
    fs::write(repo.join("README"), "bugfix").unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["add", "README"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["commit", "-m", "bugfix"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["push", "-u", "origin", "bugfix/reuse-existing"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["checkout", "master"])
        .current_dir(&repo)
        .output()
        .unwrap();

    let pre_existing = repo.join(".worktrees").join("already-there");
    tddy_workspace_bins::git_stub::command()
        .args([
            "worktree",
            "add",
            pre_existing.to_str().unwrap(),
            "bugfix/reuse-existing",
        ])
        .current_dir(&repo)
        .output()
        .expect("worktree add existing branch");

    let session_dir = base.join("session");
    fs::create_dir_all(&session_dir).unwrap();
    let cs = Changeset {
        recipe: Some("bugfix".to_string()),
        branch_suggestion: Some("bugfix/reuse-existing".into()),
        worktree_suggestion: Some("agent-suggested-basename".into()),
        state: ChangesetState {
            current: WorkflowState::new("Reproducing"),
            ..Changeset::default().state
        },
        ..Default::default()
    };
    write_changeset_on(&tddy_fs_testing::DiskFs, &session_dir, &cs).unwrap();

    let hooks = BugfixWorkflowHooks::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            tddy_fs_testing::disk_fs(),
        ),
        None,
        tddy_fs_testing::disk_fs(),
    );
    let ctx = Context::new();
    ctx.set_sync("session_dir", session_dir.clone());
    ctx.set_sync("output_dir", repo.clone());
    ctx.set_sync("backend_name", "claude".to_string());

    // When
    hooks
        .before_task("reproduce", &ctx)
        .expect("reproduce before_task");

    // Then
    let wt: PathBuf = ctx
        .get_sync("worktree_dir")
        .expect("reproduce must set worktree_dir");

    assert_eq!(
        wt.canonicalize().unwrap_or(wt.clone()),
        pre_existing
            .canonicalize()
            .unwrap_or_else(|_| pre_existing.clone()),
        "bugfix reproduce must reuse the linked worktree whose HEAD matches branch_suggestion; \
         analyze may suggest a different directory basename — that must not force a second git worktree add"
    );

    let list = tddy_workspace_bins::git_stub::command()
        .args(["worktree", "list"])
        .current_dir(&repo)
        .output()
        .expect("worktree list");
    let list_s = String::from_utf8_lossy(&list.stdout);
    assert_eq!(
        list_s.lines().filter(|l| !l.trim().is_empty()).count(),
        2,
        "expected main checkout + one linked worktree; got:\n{list_s}"
    );
}
