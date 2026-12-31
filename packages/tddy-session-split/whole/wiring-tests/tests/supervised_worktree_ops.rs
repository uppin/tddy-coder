//! Supervised worktree & repo-existence contract (`#supervised-rpi5 4/5`):
//! `service_util` checks repo existence and cuts worktrees through a `RemoteShell` while reading
//! and writing `changeset.yaml` in the daemon-owned `session_dir`.

use std::path::PathBuf;

use async_trait::async_trait;
use tddy_projects_api::api::ProjectData;
use tddy_remote_shell_api::api::{
    ExecOutput, ExecRequest, RemoteShell, RemoteShellError, ShellAddress, StreamedExec,
};
use tddy_session_split::service_util::{
    create_session_worktree_via_shell, project_repo_root_for_user_via_shell,
};

struct FixedStatusShell {
    status: i32,
}

#[async_trait]
impl RemoteShell for FixedStatusShell {
    fn address(&self) -> ShellAddress {
        ShellAddress::new("stub", "mantas")
    }

    async fn exec(&self, _request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        Ok(ExecOutput {
            status: self.status,
            stdout: Vec::new(),
            stderr: Vec::new(),
        })
    }

    async fn exec_streamed(&self, _command: &str) -> Result<StreamedExec, RemoteShellError> {
        Err(RemoteShellError::Spawn("unused".to_string()))
    }

    fn interactive(&self, command: &str) -> tddy_remote_shell_api::api::InteractiveCommand {
        tddy_remote_shell_api::api::InteractiveCommand {
            argv: vec![
                std::ffi::OsString::from("/bin/sh"),
                std::ffi::OsString::from("-c"),
                std::ffi::OsString::from(command),
            ],
            env: Vec::new(),
            exit: tddy_remote_shell_api::api::InteractiveExit::ClientStatus,
        }
    }
}

fn a_project_at(path: &str) -> ProjectData {
    ProjectData {
        project_id: "proj-1".to_string(),
        name: "demo".to_string(),
        git_url: "git@github.com:org/demo.git".to_string(),
        main_repo_path: path.to_string(),
        main_branch_ref: Some("origin/master".to_string()),
        remote_name: None,
        host_repo_paths: Default::default(),
        accounts: Vec::new(),
        local_gh: false,
        home_session_id: None,
        orchestrator_defaults: None,
        lifecycle: Default::default(),
    }
}

#[tokio::test]
async fn project_repo_root_for_user_via_shell_accepts_a_path_only_the_shell_can_stat() {
    // Given a project whose main_repo_path does not exist for the daemon process itself,
    // but the OS-user shell reports exit 0 for `[ -d <path> ]`
    let project = a_project_at("/nonexistent-daemon-unreadable/mantas/repos/demo");
    let shell = FixedStatusShell { status: 0 };

    // When verifying the project repo root through the shell
    let resolved = project_repo_root_for_user_via_shell(&tddy_git::GitCli, &shell, &project)
        .await
        .expect("shell-verified repo root must succeed even when unreadable by daemon");

    // Then the configured main_repo_path is returned
    assert_eq!(
        resolved,
        PathBuf::from("/nonexistent-daemon-unreadable/mantas/repos/demo")
    );
}

#[tokio::test]
async fn create_session_worktree_via_shell_records_worktree_and_branch_in_changeset() {
    // Given a session directory with an initial changeset and a project repo
    let scratch = tempfile::tempdir().expect("tempdir");
    let session_dir = scratch.path().join("session");
    std::fs::create_dir_all(&session_dir).expect("mkdir session");
    let cs = tddy_core::Changeset {
        name: Some("rpi5-session".to_string()),
        branch_suggestion: Some("feature/rpi5-session".to_string()),
        ..tddy_core::Changeset::default()
    };
    tddy_core::write_changeset_on(&tddy_fs_testing::DiskFs, &session_dir, &cs)
        .expect("write changeset");
    let shell = FixedStatusShell { status: 0 };

    // When cutting the worktree through the shell
    let result = create_session_worktree_via_shell(
        &tddy_fs_testing::DiskFs,
        &tddy_git::GitCli,
        &shell,
        &scratch.path().join("repo"),
        &session_dir,
        Some("origin/master"),
    )
    .await;

    // Then the worktree path is returned and recorded in changeset.yaml
    let wt = result.expect("create_session_worktree_via_shell should succeed and persist worktree");
    let updated = tddy_core::read_changeset_on(&tddy_fs_testing::DiskFs, &session_dir)
        .expect("read updated changeset");
    assert_eq!(
        updated.worktree.as_deref(),
        Some(wt.to_string_lossy().as_ref())
    );
}
