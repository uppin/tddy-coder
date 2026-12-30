//! When `work_on_selected_branch` would create `.worktrees/<new>/`, prefer an existing linked
//! worktree whose HEAD matches the selected ref (same commit as `origin/feature/x`).

use std::fs;
use std::path::{Path, PathBuf};
use tddy_workspace_bins::git_stub::git_program;

use tddy_changeset_api::api::changeset::Changeset;
use tddy_changeset_api::api::store::write_changeset_on;
use tddy_session_worktree::worktree::{
    setup_worktree_for_session_with_integration_base,
    setup_worktree_for_session_with_optional_chain_base,
};

fn scratch(label: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("tddy-wt-pref-{}-{}", label, std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

fn init_repo_with_main(repo: &Path) {
    tddy_workspace_bins::git_stub::command()
        .args(["init"])
        .current_dir(repo)
        .output()
        .expect("git init");
    tddy_workspace_bins::git_stub::command()
        .args(["config", "user.email", "t@t.com"])
        .current_dir(repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["config", "user.name", "T"])
        .current_dir(repo)
        .output()
        .unwrap();
    fs::write(repo.join("f"), "x").unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["add", "f"])
        .current_dir(repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["commit", "-m", "c"])
        .current_dir(repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["branch", "-M", "main"])
        .current_dir(repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["remote", "add", "origin", repo.to_str().unwrap()])
        .current_dir(repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["push", "-u", "origin", "main"])
        .current_dir(repo)
        .output()
        .unwrap();
}

#[test]
fn work_on_selected_reuses_existing_worktree_at_branch_tip_instead_of_second_add() {
    // Given
    let base = scratch("prefer");
    let repo = base.join("repo");
    fs::create_dir_all(&repo).unwrap();
    init_repo_with_main(&repo);

    tddy_workspace_bins::git_stub::command()
        .args(["checkout", "-b", "feature/oauth-test", "origin/main"])
        .current_dir(&repo)
        .output()
        .expect("branch");
    fs::write(repo.join("f2"), "y").unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["add", "f2"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["commit", "-m", "feat"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["push", "-u", "origin", "feature/oauth-test"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["checkout", "main"])
        .current_dir(&repo)
        .output()
        .unwrap();

    let pre_existing = repo.join(".worktrees").join("already-there");
    tddy_workspace_bins::git_stub::command()
        .args([
            "worktree",
            "add",
            pre_existing.to_str().unwrap(),
            "feature/oauth-test",
        ])
        .current_dir(&repo)
        .output()
        .expect("worktree add");

    let session_dir = base.join("session");
    fs::create_dir_all(&session_dir).unwrap();
    let cs = Changeset {
        name: Some("MergePR".into()),
        worktree_suggestion: Some("merge-pr-would-use-this-basename".into()),
        ..Default::default()
    };
    write_changeset_on(&tddy_fs_testing::DiskFs, &session_dir, &cs).unwrap();

    let workflow_yaml = r#"
run_optional_step_x: false
demo_options: []
tool_schema_id: urn:tddy:tool/changeset-workflow
branch_worktree_intent: work_on_selected_branch
selected_branch_to_work_on: origin/feature/oauth-test
"#;
    let path = session_dir.join("changeset.yaml");
    let mut raw = fs::read_to_string(&path).unwrap();
    raw.push_str("workflow:\n");
    for line in workflow_yaml.lines() {
        raw.push_str("  ");
        raw.push_str(line);
        raw.push('\n');
    }
    fs::write(&path, raw).unwrap();

    // When
    let wt = setup_worktree_for_session_with_integration_base(
        &git_program(),
        &tddy_git::GitCli,
        &tddy_fs_testing::DiskFs,
        &repo,
        &session_dir,
        "origin/main",
    )
    .expect("setup must reuse pre-existing worktree at same tip as selected ref");

    // Then
    assert_eq!(
        wt.canonicalize().unwrap_or_else(|_| wt.clone()),
        pre_existing.canonicalize().unwrap_or_else(|_| pre_existing.clone()),
        "must not create a second worktree under a new basename when one already holds the branch tip"
    );
    let list = tddy_workspace_bins::git_stub::command()
        .args(["worktree", "list"])
        .current_dir(&repo)
        .output()
        .expect("worktree list");
    let list_s = String::from_utf8_lossy(&list.stdout);
    assert_eq!(
        list_s.lines().count(),
        2,
        "expected exactly main repo + one linked worktree; got:\n{list_s}"
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn optional_chain_base_path_reuses_existing_worktree_for_work_on_selected() {
    // Given
    let base = scratch("optional-chain");
    let repo = base.join("repo");
    fs::create_dir_all(&repo).unwrap();
    init_repo_with_main(&repo);

    tddy_workspace_bins::git_stub::command()
        .args(["checkout", "-b", "feature/oauth-chain", "origin/main"])
        .current_dir(&repo)
        .output()
        .expect("branch");
    fs::write(repo.join("fc"), "z").unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["add", "fc"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["commit", "-m", "feat"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["push", "-u", "origin", "feature/oauth-chain"])
        .current_dir(&repo)
        .output()
        .unwrap();
    tddy_workspace_bins::git_stub::command()
        .args(["checkout", "main"])
        .current_dir(&repo)
        .output()
        .unwrap();

    let pre_existing = repo.join(".worktrees").join("chain-existing");
    tddy_workspace_bins::git_stub::command()
        .args([
            "worktree",
            "add",
            pre_existing.to_str().unwrap(),
            "feature/oauth-chain",
        ])
        .current_dir(&repo)
        .output()
        .expect("worktree add");

    let session_dir = base.join("session");
    fs::create_dir_all(&session_dir).unwrap();
    let cs = Changeset {
        name: Some("MergePR".into()),
        worktree_suggestion: Some("merge-pr-would-use-this-basename".into()),
        ..Default::default()
    };
    write_changeset_on(&tddy_fs_testing::DiskFs, &session_dir, &cs).unwrap();

    let workflow_yaml = r#"
run_optional_step_x: false
demo_options: []
tool_schema_id: urn:tddy:tool/changeset-workflow
branch_worktree_intent: work_on_selected_branch
selected_branch_to_work_on: origin/feature/oauth-chain
"#;
    let path = session_dir.join("changeset.yaml");
    let mut raw = fs::read_to_string(&path).unwrap();
    raw.push_str("workflow:\n");
    for line in workflow_yaml.lines() {
        raw.push_str("  ");
        raw.push_str(line);
        raw.push('\n');
    }
    fs::write(&path, raw).unwrap();

    // When
    let wt = setup_worktree_for_session_with_optional_chain_base(
        &git_program(),
        &tddy_git::GitCli,
        &tddy_fs_testing::DiskFs,
        &repo,
        &session_dir,
        None,
    )
    .expect("optional-chain setup must reuse pre-existing worktree");

    // Then
    assert_eq!(
        wt.canonicalize().unwrap_or_else(|_| wt.clone()),
        pre_existing.canonicalize().unwrap_or_else(|_| pre_existing.clone()),
        "merge-pr-style entrypoint must not add a second worktree when one already matches the branch tip"
    );
    let list = tddy_workspace_bins::git_stub::command()
        .args(["worktree", "list"])
        .current_dir(&repo)
        .output()
        .expect("worktree list");
    let list_s = String::from_utf8_lossy(&list.stdout);
    assert_eq!(
        list_s.lines().count(),
        2,
        "expected exactly main repo + one linked worktree; got:\n{list_s}"
    );

    let _ = fs::remove_dir_all(&base);
}
