//! Project branch listing and default-remote resolution driven through a `RemoteShell`
//! (`OsUserShell` on supervised hosts), proving no in-process git or directory probe touches the
//! user's repository.

use std::collections::HashMap;
use std::path::Path;

use pretty_assertions::assert_eq;
use tddy_projects::project_storage::{write_projects_on, ProjectData};
use tddy_remote_shell_testing::{ExecOutput, InMemoryShell};
use tddy_session_split::as_user_project_git::{
    effective_remote_name_for_project_via_shell, list_project_branches_via_shell,
};

const USER_REPO: &str = "/nonexistent-on-host/home/alice/repos/app";
const PROJECT_ID: &str = "proj-branches-as-user";

fn project_with_remote(remote_name: Option<&str>) -> ProjectData {
    ProjectData {
        project_id: PROJECT_ID.to_string(),
        name: "app".to_string(),
        git_url: String::new(),
        main_repo_path: USER_REPO.to_string(),
        main_branch_ref: None,
        remote_name: remote_name.map(str::to_string),
        host_repo_paths: HashMap::new(),
        accounts: Vec::new(),
        local_gh: false,
        home_session_id: None,
        orchestrator_defaults: None,
        lifecycle: Default::default(),
    }
}

#[tokio::test]
async fn effective_remote_name_prefers_upstream_from_users_shell_over_project_config() {
    // Given — project config says `backup`, but the user's main worktree tracks `upstream/master`
    let projects = tempfile::tempdir().expect("projects dir");
    write_projects_on(
        &tddy_fs_testing::DiskFs,
        projects.path(),
        &[project_with_remote(Some("backup"))],
    )
    .expect("write");
    let shell = InMemoryShell::new("alice");
    shell.answers(
        format!("git -C '{USER_REPO}' rev-parse --abbrev-ref '@{{upstream}}'"),
        ExecOutput::succeeded("upstream/master\n"),
    );

    // When
    let remote = effective_remote_name_for_project_via_shell(
        &tddy_git::GitCli,
        &tddy_projects::project_storage::FileProjectStore::new(tddy_fs_testing::disk_fs()),
        &shell,
        projects.path(),
        PROJECT_ID,
        Path::new(USER_REPO),
    )
    .await
    .expect("remote resolves via user shell");

    // Then
    assert_eq!(remote, "upstream");
}

#[tokio::test]
async fn effective_remote_name_falls_back_to_configured_remote_when_detached_in_users_shell() {
    // Given — detached HEAD in the user's repo, project config specifies `upstream`
    let projects = tempfile::tempdir().expect("projects dir");
    write_projects_on(
        &tddy_fs_testing::DiskFs,
        projects.path(),
        &[project_with_remote(Some("upstream"))],
    )
    .expect("write");
    let shell = InMemoryShell::new("alice");
    shell.answers(
        format!("git -C '{USER_REPO}' rev-parse --abbrev-ref '@{{upstream}}'"),
        ExecOutput::exited(128, "fatal: HEAD does not point to a branch"),
    );

    // When
    let remote = effective_remote_name_for_project_via_shell(
        &tddy_git::GitCli,
        &tddy_projects::project_storage::FileProjectStore::new(tddy_fs_testing::disk_fs()),
        &shell,
        projects.path(),
        PROJECT_ID,
        Path::new(USER_REPO),
    )
    .await
    .expect("falls back to project config");

    // Then
    assert_eq!(remote, "upstream");
}

#[tokio::test]
async fn list_project_branches_runs_all_git_and_dir_checks_through_the_users_shell() {
    // Given — a repo path that does NOT exist on the daemon host, reachable only through the shell
    let projects = tempfile::tempdir().expect("projects dir");
    let project = project_with_remote(None);
    write_projects_on(
        &tddy_fs_testing::DiskFs,
        projects.path(),
        std::slice::from_ref(&project),
    )
    .expect("write");
    let shell = InMemoryShell::new("alice");
    shell.answers(format!("[ -d '{USER_REPO}' ]"), ExecOutput::succeeded(""));
    shell.answers(
        format!("git -C '{USER_REPO}' rev-parse --abbrev-ref '@{{upstream}}'"),
        ExecOutput::succeeded("upstream/master\n"),
    );
    shell.answers(
        format!("git -C '{USER_REPO}' branch -r --sort=-committerdate --format='%(refname:short)'"),
        ExecOutput::succeeded(
            "upstream/HEAD\nupstream/feature/one\norigin/unrelated\nupstream/master\n",
        ),
    );

    // When
    let (branches, default_remote) = list_project_branches_via_shell(
        &tddy_git::GitCli,
        &tddy_projects::project_storage::FileProjectStore::new(tddy_fs_testing::disk_fs()),
        &shell,
        projects.path(),
        &project,
        50,
    )
    .await
    .expect("list_project_branches succeeds via user shell");

    // Then
    assert_eq!(default_remote, "upstream");
    assert_eq!(
        branches,
        vec![
            "upstream/feature/one".to_string(),
            "upstream/master".to_string(),
        ]
    );
}
