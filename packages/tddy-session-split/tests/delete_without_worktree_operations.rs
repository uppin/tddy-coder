//! A delete run as the session's user refuses, before anything goes, a session that has a worktree
//! of its own when the caller was given nothing that removes one.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;
use tddy_git_exec_contract::GitProgram;
use tddy_projects_api::api::ProjectStore;
use tddy_remote_shell_api::api::{
    ExecOutput, ExecRequest, InteractiveCommand, InteractiveExit, RemoteShell, RemoteShellError,
    ShellAddress, StreamedExec,
};
use tddy_rpc::Status;
use tddy_session_activity_api::api::session_records::SessionDeletion;
use tddy_session_split::as_user_session_deletion::delete_session_directory_via_shell;
use tddy_worktree_service_api::api::host_worktrees::HostWorktrees;

/// A shell that counts what it was asked to run.
#[derive(Default)]
struct CountingShell {
    commands: AtomicUsize,
}

#[async_trait]
impl RemoteShell for CountingShell {
    fn address(&self) -> ShellAddress {
        ShellAddress::new("stub", "mantas")
    }

    async fn exec(&self, _request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        self.commands.fetch_add(1, Ordering::SeqCst);
        Ok(ExecOutput {
            status: 0,
            stdout: Vec::new(),
            stderr: Vec::new(),
        })
    }

    async fn exec_streamed(&self, _command: &str) -> Result<StreamedExec, RemoteShellError> {
        Err(RemoteShellError::Spawn("unused".to_string()))
    }

    fn interactive(&self, _command: &str) -> InteractiveCommand {
        InteractiveCommand {
            argv: Vec::new(),
            env: Vec::new(),
            exit: InteractiveExit::ClientStatus,
        }
    }
}

/// The records of a workspace session with a worktree of its own: what a delete reads before it
/// refuses. Deleting anything fails the test.
struct ItsOwnWorktreeRecords;

impl SessionDeletion for ItsOwnWorktreeRecords {
    fn worktree_removal_applies_to(&self, _session_type: &str) -> bool {
        true
    }

    fn records_its_own_worktree(&self, _session_dir: &Path, _worktree: &Path) -> bool {
        true
    }

    fn delete_session_directory(
        &self,
        _git: &GitProgram,
        _sessions_base: &Path,
        _session_id: &str,
        _projects: Option<(&dyn ProjectStore, &Path)>,
        _worktrees: Option<&dyn HostWorktrees>,
    ) -> Result<(), Status> {
        panic!("a refused delete removed the session directory")
    }

    fn delete_session_directory_keeping_worktree(
        &self,
        _sessions_base: &Path,
        _session_id: &str,
    ) -> Result<(), Status> {
        panic!("a refused delete removed the session directory")
    }
}

#[tokio::test]
async fn a_session_with_its_own_worktree_is_left_whole_when_nothing_removes_worktrees() {
    // Given a workspace session whose changeset records the worktree cut for it
    let temp = tempfile::tempdir().unwrap();
    let worktree = temp.path().join("repo/.worktrees/workspace-as-user");
    std::fs::create_dir_all(&worktree).unwrap();
    let base = temp.path().join("tddy-home");
    let session_id = "as-user-own-worktree";
    let session_dir = tddy_core::session_lifecycle::unified_session_dir_path(&base, session_id);
    std::fs::create_dir_all(&session_dir).unwrap();
    std::fs::write(
        session_dir.join(".session.yaml"),
        format!(
            "session_id: {session_id}\nproject_id: proj-1\ncreated_at: \"2026-03-21T10:00:00Z\"\n\
             updated_at: \"2026-03-21T10:00:00Z\"\nstatus: exited\nsession_type: workspace\n\
             repo_path: {}\n",
            worktree.display()
        ),
    )
    .unwrap();
    tddy_core::write_changeset_on(
        &tddy_fs_testing::DiskFs,
        &session_dir,
        &tddy_core::Changeset {
            worktree: Some(worktree.to_string_lossy().to_string()),
            ..tddy_core::Changeset::default()
        },
    )
    .unwrap();
    let shell = CountingShell::default();

    // When it is deleted with no worktree removal installed
    let refusal = delete_session_directory_via_shell(
        &tddy_fs_testing::DiskFs,
        &shell,
        None,
        &base,
        session_id,
        None,
        &ItsOwnWorktreeRecords,
    )
    .await
    .unwrap_err();

    // Then the delete is refused by name and nothing was removed or run
    assert!(refusal.message.contains("no worktree operations"));
    assert!(session_dir.is_dir(), "the session directory must be left");
    assert!(worktree.is_dir(), "the worktree must be left");
    assert_eq!(shell.commands.load(Ordering::SeqCst), 0);
}
