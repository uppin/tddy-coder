//! Resume: when `changeset.worktree` is missing but a git-linked worktree already exists at the
//! derived path, session setup must detect and reuse it instead of failing with "path already exists".

use std::fs;
use std::path::{Path, PathBuf};
use tddy_workspace_bins::git_stub::git_program;

use tddy_changeset_api::api::changeset::Changeset;
use tddy_changeset_api::api::store::{read_changeset_on, write_changeset_on};
use tddy_session_worktree::worktree::setup_worktree_for_session_with_integration_base;

fn scratch(label: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("tddy-wt-resume-{}-{}", label, std::process::id()));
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
fn setup_worktree_reuses_existing_linked_worktree_when_changeset_omits_worktree_path() {
    // Given
    let base = scratch("reuse");
    let repo = base.join("repo");
    fs::create_dir_all(&repo).unwrap();
    init_repo_with_main(&repo);

    let session_dir = base.join("session");
    fs::create_dir_all(&session_dir).unwrap();
    let cs = Changeset {
        name: Some("ResumeReuse".into()),
        branch_suggestion: Some("main".into()),
        worktree_suggestion: Some("resume-wt".into()),
        ..Default::default()
    };
    write_changeset_on(&tddy_fs_testing::DiskFs, &session_dir, &cs).unwrap();

    let workflow_yaml = r#"
run_optional_step_x: false
demo_options: []
tool_schema_id: urn:tddy:tool/changeset-workflow
branch_worktree_intent: work_on_selected_branch
selected_branch_to_work_on: main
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

    let wt_first = setup_worktree_for_session_with_integration_base(
        &git_program(),
        &tddy_git::GitCli,
        &tddy_fs_testing::DiskFs,
        &repo,
        &session_dir,
        "origin/main",
    )
    .expect("first worktree setup");

    // Simulate resume: strip worktree path from changeset
    let mut cs = read_changeset_on(&tddy_fs_testing::DiskFs, &session_dir).unwrap();
    cs.worktree = None;
    cs.repo_path = None;
    write_changeset_on(&tddy_fs_testing::DiskFs, &session_dir, &cs).unwrap();

    // When
    let wt_second = setup_worktree_for_session_with_integration_base(
        &git_program(),
        &tddy_git::GitCli,
        &tddy_fs_testing::DiskFs,
        &repo,
        &session_dir,
        "origin/main",
    )
    .expect("must reuse existing git worktree when the directory is already linked; got error");

    // Then
    assert_eq!(
        wt_first.canonicalize().unwrap_or_else(|_| wt_first.clone()),
        wt_second
            .canonicalize()
            .unwrap_or_else(|_| wt_second.clone()),
        "resume must return the same worktree path as the first setup"
    );

    let _ = fs::remove_dir_all(&base);
}
