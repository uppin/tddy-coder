use std::path::Path;
use std::sync::Arc;
use tddy_git_exec_contract::{GitProgram, GitResolver};
use tddy_remote_shell_api::api::RemoteShell;
use tddy_service_interface::proto::session::CloseSessionCommit;
use tddy_service_interface::proto::session::CloseSessionDirtyFile;
use tddy_service_interface::proto::session::CloseSessionWorktree;
use tddy_session_split::service_util::supervised_shell_for_user;
use tddy_worktree_service_api::api::host_worktrees::HostWorktrees;
use tddy_worktree_service_rules::loss::{DirtyChange, WorktreeLoss};
use tddy_worktree_service_rules::removal::path_is_present_on;

use super::close_task;

/// The base the session's worktree was cut from, as its changeset recorded it.
pub(super) fn recorded_base(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    session_dir: &Path,
) -> Option<String> {
    tddy_core::read_changeset_on(&**fs, session_dir)
        .ok()?
        .effective_worktree_integration_base_ref
        .filter(|base| !base.trim().is_empty())
}

/// The branch the session's changeset records — what a worktree no longer on disk was on.
pub(super) fn recorded_branch(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    session_dir: &Path,
) -> String {
    tddy_core::read_changeset_on(&**fs, session_dir)
        .ok()
        .and_then(|changeset| changeset.branch)
        .unwrap_or_default()
}

/// Read a worktree on this host through `shell` (the session user's `OsUserShell` on a supervised
/// host): checks presence, reads uncommitted/unpushed loss, and reads its branch without running
/// git or filesystem stats as the daemon user.
pub(super) async fn read_host_worktree_via_shell(
    worktrees: &Arc<dyn HostWorktrees>,
    shell: &dyn RemoteShell,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    path: &Path,
    base: Option<&str>,
    session_dir: &Path,
) -> (CloseSessionWorktree, bool) {
    let view = CloseSessionWorktree::default();
    let Some(worktree) = path.to_str() else {
        return (
            unavailable(view, format!("{} is not valid UTF-8", path.display())),
            false,
        );
    };
    match worktrees.target_path_is_present(shell, worktree).await {
        Err(refusal) => (unavailable(view, refusal.message().to_string()), false),
        Ok(false) => (
            CloseSessionWorktree {
                branch: recorded_branch(fs, session_dir),
                ..view
            },
            false,
        ),
        Ok(true) => match worktrees
            .read_target_worktree_loss(shell, worktree, base)
            .await
        {
            Ok(loss) => (
                CloseSessionWorktree {
                    branch: target_branch(shell, worktree).await,
                    ..with_loss(view, loss)
                },
                true,
            ),
            Err(refusal) => (unavailable(view, refusal.message().to_string()), true),
        },
    }
}

/// Read a worktree on this host for `os_user`: routes through `OsUserShell` on a supervised
/// cross-user host so git and stat run as the session user, keeping the in-process path otherwise.
pub(super) async fn read_host_worktree_for_user(
    worktrees: &Arc<dyn HostWorktrees>,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    git: &GitResolver,
    path: &Path,
    base: Option<&str>,
    session_dir: &Path,
    os_user: &str,
) -> (CloseSessionWorktree, bool) {
    if let Some(shell) = supervised_shell_for_user(fs, os_user) {
        return read_host_worktree_via_shell(
            worktrees,
            shell.as_ref(),
            fs,
            path,
            base,
            session_dir,
        )
        .await;
    }
    // Only "no such file" is gone: a worktree that cannot be looked at is never read as one
    // that holds nothing.
    match path_is_present_on(&**fs, path) {
        Ok(true) => (
            read_local_worktree(worktrees, git, path, base).await,
            true,
        ),
        Ok(false) => (
            CloseSessionWorktree {
                branch: recorded_branch(fs, session_dir),
                ..CloseSessionWorktree::default()
            },
            false,
        ),
        Err(error) => (
            unavailable(CloseSessionWorktree::default(), error.to_string()),
            false,
        ),
    }
}

/// Remove a worktree on this host through `shell`, enforcing the same "reappeared since preview"
/// check as the in-process path.
pub(super) async fn remove_local_worktree_via_shell(
    worktrees: &Arc<dyn HostWorktrees>,
    shell: &dyn RemoteShell,
    repo: &Path,
    worktree: &Path,
    planned_present: bool,
) -> Result<String, String> {
    let repo_str = repo
        .to_str()
        .ok_or_else(|| format!("{} is not valid UTF-8", repo.display()))?;
    let worktree_str = worktree
        .to_str()
        .ok_or_else(|| format!("{} is not valid UTF-8", worktree.display()))?;
    let there = worktrees
        .target_path_is_present(shell, worktree_str)
        .await
        .map_err(|refusal| refusal.message().to_string())?;
    if there && !planned_present {
        return Err(close_task::reappeared());
    }
    let already_gone = !there;
    worktrees
        .force_remove_worktree_via_shell(shell, repo_str, worktree_str)
        .await
        .map_err(|refusal| refusal.message().to_string())?;
    Ok(if already_gone {
        "already gone".to_string()
    } else {
        "removed".to_string()
    })
}

/// Remove a conversation worktree that recorded no base ref, routing through `OsUserShell` on a
/// supervised cross-user host.
pub(super) async fn remove_conversation_worktree_without_base_for_user(
    worktrees: &Arc<dyn HostWorktrees>,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    git: &GitResolver,
    os_user: &str,
    session_worktree: &Path,
    root: &Path,
) -> Result<String, String> {
    if let Some(shell) = supervised_shell_for_user(fs, os_user) {
        let repo_str = session_worktree
            .to_str()
            .ok_or_else(|| format!("{} is not valid UTF-8", session_worktree.display()))?;
        let root_str = root
            .to_str()
            .ok_or_else(|| format!("{} is not valid UTF-8", root.display()))?;
        worktrees
            .force_remove_worktree_via_shell(shell.as_ref(), repo_str, root_str)
            .await
            .map(|()| "removed; it recorded no base ref".to_string())
            .map_err(|refusal| refusal.message().to_string())
    } else {
        let (repo, root) = (session_worktree.to_path_buf(), root.to_path_buf());
        let git = git().map_err(|e| e.to_string())?;
        let fs = std::sync::Arc::clone(fs);
        let worktrees = Arc::clone(worktrees);
        tokio::task::spawn_blocking(move || {
            worktrees.force_remove_worktree_under_repo(&git, &*fs, &repo, &root)
        })
        .await
        .map_err(|e| format!("the removal did not finish: {e}"))?
        .map(|()| "removed; it recorded no base ref".to_string())
        .map_err(|error| error.to_string())
    }
}

/// List directory names inside `directory` through `shell`. Returns `Ok(Vec::new())` when
/// `directory` does not exist.
pub(super) async fn conversation_directory_names_via_shell(
    worktrees: &Arc<dyn HostWorktrees>,
    shell: &dyn RemoteShell,
    directory: &Path,
) -> Result<Vec<String>, String> {
    let dir_str = directory
        .to_str()
        .ok_or_else(|| format!("{} is not valid UTF-8", directory.display()))?;
    let present = worktrees
        .target_path_is_present(shell, dir_str)
        .await
        .map_err(|refusal| refusal.message().to_string())?;
    if !present {
        return Ok(Vec::new());
    }
    let quoted_dir = tddy_core::shell_single_quote(dir_str);
    let command =
        format!("for p in {quoted_dir}/*; do [ -d \"$p\" ] && printf '%s\\n' \"${{p##*/}}\"; done");
    let out = shell
        .exec(tddy_remote_shell_api::api::ExecRequest::new(command))
        .await
        .map_err(|e| e.to_string())?;
    if out.status != 0 && !out.stdout.is_empty() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let mut names: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    names.sort();
    Ok(names)
}

/// A worktree on this host: what removing it would lose, and the branch it is on.
pub(super) async fn read_local_worktree(
    worktrees: &Arc<dyn HostWorktrees>,
    git: &GitResolver,
    path: &Path,
    base: Option<&str>,
) -> CloseSessionWorktree {
    let view = CloseSessionWorktree::default();
    let (worktree, base) = (path.to_path_buf(), base.map(str::to_string));
    let git = match git() {
        Ok(git) => git,
        Err(error) => return unavailable(view, error.to_string()),
    };
    let worktrees = Arc::clone(worktrees);
    let read = tokio::task::spawn_blocking(move || {
        worktrees
            .read_local_worktree_loss(&git, &worktree, base.as_deref())
            .map(|loss| (loss, local_branch(&git, &worktree)))
    })
    .await;
    match read {
        Ok(Ok((loss, branch))) => CloseSessionWorktree {
            branch,
            ..with_loss(view, loss)
        },
        Ok(Err(error)) => unavailable(view, error.to_string()),
        Err(error) => unavailable(view, format!("the read did not finish: {error}")),
    }
}

/// The branch checked out in `worktree`; empty on a detached `HEAD`.
fn local_branch(git: &GitProgram, worktree: &Path) -> String {
    git.command()
        .arg("-C")
        .arg(worktree)
        .args(["symbolic-ref", "--short", "-q", "HEAD"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_default()
}

/// The branch checked out in `worktree` on a target; empty on a detached `HEAD`.
pub(super) async fn target_branch(
    shell: &dyn RemoteShell,
    worktree: &str,
) -> String {
    let command = format!(
        "git -C {} symbolic-ref --short -q HEAD",
        tddy_core::shell_single_quote(worktree)
    );
    match shell
        .exec(tddy_remote_shell_api::api::ExecRequest::new(command))
        .await
    {
        Ok(output) if output.status == 0 => {
            String::from_utf8_lossy(&output.stdout).trim().to_string()
        }
        _ => String::new(),
    }
}

/// `view` carrying what removing it would lose.
pub(super) fn with_loss(view: CloseSessionWorktree, loss: WorktreeLoss) -> CloseSessionWorktree {
    CloseSessionWorktree {
        dirty_files: loss
            .dirty_files
            .into_iter()
            .map(|file| CloseSessionDirtyFile {
                path: file.path,
                change: change_name(file.change).to_string(),
            })
            .collect(),
        unpushed_commits: loss
            .unpushed
            .into_iter()
            .map(|commit| CloseSessionCommit {
                sha: commit.sha,
                subject: commit.subject,
            })
            .collect(),
        unpushed_commit_count: loss.unpushed_count,
        ..view
    }
}

/// `view`, which could not be read, saying why.
pub(super) fn unavailable(view: CloseSessionWorktree, reason: String) -> CloseSessionWorktree {
    CloseSessionWorktree {
        unavailable_reason: reason,
        ..view
    }
}

/// A dirty file's change as the wire names it.
fn change_name(change: DirtyChange) -> &'static str {
    match change {
        DirtyChange::Modified => "modified",
        DirtyChange::Staged => "staged",
        DirtyChange::Untracked => "untracked",
        DirtyChange::Deleted => "deleted",
        DirtyChange::Renamed => "renamed",
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use async_trait::async_trait;
    use tddy_daemon_extensions::WorktreeSnapshot;
    use tddy_daemon_kernel_api::api::UserDirs;
    use tddy_git_exec_contract::GitProgram;
    use tddy_projects_api::api::ProjectStore;
    use tddy_remote_shell_api::api::{
        ExecOutput, ExecRequest, InteractiveCommand, InteractiveExit, RemoteShell,
        RemoteShellError, ShellAddress, StreamedExec,
    };
    use tddy_rpc::Status;
    use tddy_worktree_service_api::api::filesystem_space::{FilesystemSpace, FilesystemSpaceProbe};
    use tddy_worktree_service_api::api::git_key_gate::{GitKeyGate, KeyAsking};
    use tddy_worktree_service_api::api::host_worktrees::{
        HostWorktrees, LocalWorktreeRemoval, TargetWorktreeRemoval, WorktreeLossReads,
        WorktreeMeasurement,
    };
    use tddy_worktree_service_api::api::session_worktree_removal::{
        SessionWorktreeRemoval, WorktreeRemovalOutcome,
    };
    use tddy_worktree_service_api::api::worktree_files::WorktreeFiles;
    use tddy_worktree_service_api::api::worktree_inspection::{
        RemoteKeySettling, WorktreeInspection,
    };
    use tddy_worktree_service_rules::files::{WorktreeEntry, WorktreeFileContent};
    use tddy_worktree_service_rules::loss::{SyncState, WorktreeLoss, WorktreeSyncError};
    use tddy_worktree_service_rules::removal::{CleanWorktreeError, RemoveWorktreeError};
    use tddy_worktree_service_rules::sizes::WorktreeDiffRow;

    use super::{read_host_worktree_via_shell, remove_local_worktree_via_shell};

    /// A target's answers, scripted: whether the worktree is there, and what reading its loss gives.
    struct ScriptedWorktrees {
        present: bool,
        loss: Result<WorktreeLoss, String>,
        removals: Mutex<Vec<String>>,
    }

    impl ScriptedWorktrees {
        fn answering(present: bool, loss: Result<WorktreeLoss, String>) -> Arc<Self> {
            Arc::new(Self {
                present,
                loss,
                removals: Mutex::new(Vec::new()),
            })
        }

        fn removals(&self) -> Vec<String> {
            self.removals.lock().unwrap().clone()
        }
    }

    impl HostWorktrees for ScriptedWorktrees {}

    impl WorktreeInspection for ScriptedWorktrees {
        fn clean_worktree_under_repo(
            &self,
            _git: &GitProgram,
            _repo_root: &Path,
            _worktree_path: &Path,
        ) -> Result<(), CleanWorktreeError> {
            panic!("clean_worktree_under_repo: a close cleans no worktree")
        }

        fn worktree_path_is_listed(
            &self,
            _git: &GitProgram,
            _repo_root: &Path,
            _worktree_path: &Path,
        ) -> bool {
            panic!("worktree_path_is_listed: a close lists no worktree")
        }

        fn list_worktree_diff_rows(
            &self,
            _git: &GitProgram,
            _main_repo: &Path,
        ) -> Vec<WorktreeDiffRow> {
            panic!("list_worktree_diff_rows: a close lists no worktree")
        }

        fn read_sync_state(
            &self,
            _git: &GitProgram,
            _worktree: &Path,
        ) -> Result<SyncState, WorktreeSyncError> {
            panic!("read_sync_state: a close reads no sync state")
        }

        fn project_main_repo_on_host(
            &self,
            _projects: &dyn ProjectStore,
            _user_dirs: &dyn UserDirs,
            _tddy_data_dir: &Path,
            _os_user: &str,
            _local_id: &str,
            _project_id: &str,
        ) -> Result<PathBuf, Status> {
            panic!("project_main_repo_on_host: a close looks up no project")
        }
    }

    #[async_trait]
    impl RemoteKeySettling for ScriptedWorktrees {
        async fn settle_the_remote_key(
            &self,
            _git: &GitProgram,
            _gate: &dyn GitKeyGate,
            _worktree: &Path,
            _remote: &str,
            _os_user: &str,
            _asking: KeyAsking,
        ) -> Result<(), WorktreeSyncError> {
            panic!("settle_the_remote_key: a close reaches no remote")
        }
    }

    impl FilesystemSpaceProbe for ScriptedWorktrees {
        fn local_filesystem_space(&self, _path: &Path) -> Option<FilesystemSpace> {
            panic!("local_filesystem_space: a close measures no filesystem")
        }
    }

    impl WorktreeFiles for ScriptedWorktrees {
        fn listed_files(
            &self,
            _git: &GitProgram,
            _worktree_root: &Path,
        ) -> Result<Vec<String>, Status> {
            panic!("listed_files: a close reads no worktree file")
        }

        fn directory_entries(
            &self,
            _git: &GitProgram,
            _fs: &dyn tddy_fs_contract::Fs,
            _worktree_root: &Path,
            _rel_path: &str,
        ) -> Result<Vec<WorktreeEntry>, Status> {
            panic!("directory_entries: a close reads no worktree file")
        }

        fn read_utf8(
            &self,
            _git: &GitProgram,
            _fs: &dyn tddy_fs_contract::Fs,
            _worktree_root: &Path,
            _rel_path: &str,
        ) -> Result<WorktreeFileContent, Status> {
            panic!("read_utf8: a close reads no worktree file")
        }
    }

    #[async_trait]
    impl TargetWorktreeRemoval for ScriptedWorktrees {
        async fn target_path_is_present(
            &self,
            _shell: &dyn RemoteShell,
            _path: &str,
        ) -> Result<bool, Status> {
            Ok(self.present)
        }

        async fn force_remove_worktree_via_shell(
            &self,
            _shell: &dyn RemoteShell,
            repo: &str,
            worktree: &str,
        ) -> Result<(), Status> {
            self.removals
                .lock()
                .unwrap()
                .push(format!("{repo} {worktree}"));
            Ok(())
        }

        async fn remove_target_worktree(
            &self,
            _shell: &dyn RemoteShell,
            worktree: &str,
        ) -> Result<(), Status> {
            unimplemented!("no target removal is asked: {worktree}")
        }
    }

    #[async_trait]
    impl WorktreeLossReads for ScriptedWorktrees {
        fn read_local_worktree_loss(
            &self,
            _git: &GitProgram,
            worktree: &Path,
            _base: Option<&str>,
        ) -> Result<WorktreeLoss, WorktreeSyncError> {
            unimplemented!("no local read is asked: {}", worktree.display())
        }

        async fn read_target_worktree_loss(
            &self,
            _shell: &dyn RemoteShell,
            _worktree: &str,
            _base: Option<&str>,
        ) -> Result<WorktreeLoss, Status> {
            self.loss.clone().map_err(Status::internal)
        }
    }

    #[async_trait]
    impl SessionWorktreeRemoval for ScriptedWorktrees {
        async fn remove_session_worktree(
            &self,
            _shell: &dyn RemoteShell,
            _repo: Option<&str>,
            worktree: &str,
            _allow_rm_fallback: bool,
        ) -> Result<WorktreeRemovalOutcome, String> {
            unimplemented!("no session removal is asked: {worktree}")
        }

        async fn prune_worktree_registration(
            &self,
            _shell: &dyn RemoteShell,
            repo: &str,
        ) -> Result<(), String> {
            unimplemented!("no prune is asked: {repo}")
        }
    }

    impl LocalWorktreeRemoval for ScriptedWorktrees {
        fn remove_worktree_under_repo(
            &self,
            _git: &GitProgram,
            _repo_root: &Path,
            worktree_path: &Path,
        ) -> Result<(), RemoveWorktreeError> {
            unimplemented!("no local removal is asked: {}", worktree_path.display())
        }

        fn force_remove_worktree_under_repo(
            &self,
            _git: &GitProgram,
            _fs: &dyn tddy_fs_contract::Fs,
            _repo_root: &Path,
            worktree_path: &Path,
        ) -> Result<(), RemoveWorktreeError> {
            unimplemented!("no local removal is asked: {}", worktree_path.display())
        }

        fn release_bazel_cache_on_this_host(&self, worktree: &Path) {
            unimplemented!("no cache release is asked: {}", worktree.display())
        }
    }

    impl WorktreeMeasurement for ScriptedWorktrees {
        fn snapshot_worktree_within(
            &self,
            _git: &GitProgram,
            worktree_root: &Path,
            _budget: Duration,
        ) -> WorktreeSnapshot {
            unimplemented!("no measurement is asked: {}", worktree_root.display())
        }
    }

    /// A target shell that answers the branch query with `feat/as-user`.
    struct BranchShell;

    #[async_trait]
    impl RemoteShell for BranchShell {
        fn address(&self) -> ShellAddress {
            ShellAddress::new("os-user", "testuser")
        }

        async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
            Ok(if request.command.contains("symbolic-ref --short") {
                ExecOutput::succeeded(b"feat/as-user\n".to_vec())
            } else {
                ExecOutput::succeeded(Vec::new())
            })
        }

        async fn exec_streamed(&self, _command: &str) -> Result<StreamedExec, RemoteShellError> {
            Err(RemoteShellError::Spawn(
                "streamed exec unused in unit test".to_string(),
            ))
        }

        fn interactive(&self, _command: &str) -> InteractiveCommand {
            InteractiveCommand {
                argv: Vec::new(),
                env: Vec::new(),
                exit: InteractiveExit::ClientStatus,
            }
        }
    }

    const WORKTREE: &str = "/home/dev/repo/.worktrees/wt-1";

    #[tokio::test]
    async fn a_worktree_that_is_there_is_read_with_the_branch_the_shell_names() {
        // Given
        let session_dir = tempfile::tempdir().unwrap();
        let worktrees: Arc<dyn HostWorktrees> =
            ScriptedWorktrees::answering(true, Ok(WorktreeLoss::default()));

        // When
        let (view, present) = read_host_worktree_via_shell(
            &worktrees,
            &BranchShell,
            &tddy_fs_testing::disk_fs(),
            Path::new(WORKTREE),
            Some("origin/master"),
            session_dir.path(),
        )
        .await;

        // Then
        assert!(present, "worktree must be reported present");
        assert_eq!(view.unavailable_reason, "");
        assert_eq!(view.branch, "feat/as-user");
    }

    #[tokio::test]
    async fn a_worktree_that_is_gone_is_read_as_holding_nothing() {
        // Given
        let session_dir = tempfile::tempdir().unwrap();
        let worktrees: Arc<dyn HostWorktrees> =
            ScriptedWorktrees::answering(false, Ok(WorktreeLoss::default()));

        // When
        let (view, present) = read_host_worktree_via_shell(
            &worktrees,
            &BranchShell,
            &tddy_fs_testing::disk_fs(),
            Path::new(WORKTREE),
            None,
            session_dir.path(),
        )
        .await;

        // Then
        assert_eq!(
            (present, view.unavailable_reason, view.dirty_files.len()),
            (false, String::new(), 0)
        );
    }

    #[tokio::test]
    async fn a_worktree_whose_loss_cannot_be_read_says_why() {
        // Given
        let session_dir = tempfile::tempdir().unwrap();
        let worktrees: Arc<dyn HostWorktrees> =
            ScriptedWorktrees::answering(true, Err("the target hung up".to_string()));

        // When
        let (view, present) = read_host_worktree_via_shell(
            &worktrees,
            &BranchShell,
            &tddy_fs_testing::disk_fs(),
            Path::new(WORKTREE),
            None,
            session_dir.path(),
        )
        .await;

        // Then
        assert_eq!(
            (present, view.unavailable_reason.as_str()),
            (true, "the target hung up")
        );
    }

    #[tokio::test]
    async fn a_removed_worktree_is_reported_removed() {
        // Given
        let scripted = ScriptedWorktrees::answering(true, Ok(WorktreeLoss::default()));
        let worktrees: Arc<dyn HostWorktrees> = scripted.clone();

        // When
        let note = remove_local_worktree_via_shell(
            &worktrees,
            &BranchShell,
            Path::new("/home/dev/repo"),
            Path::new(WORKTREE),
            true,
        )
        .await
        .expect("removal via user shell must succeed");

        // Then
        assert_eq!(note, "removed");
        assert_eq!(
            scripted.removals(),
            vec![format!("/home/dev/repo {WORKTREE}")]
        );
    }

    #[tokio::test]
    async fn remove_local_worktree_via_shell_refuses_worktree_that_reappeared_since_preview() {
        // Given a worktree that was absent at preview (`planned_present = false`) but is now present
        let scripted = ScriptedWorktrees::answering(true, Ok(WorktreeLoss::default()));
        let worktrees: Arc<dyn HostWorktrees> = scripted.clone();

        // When the close task attempts removal
        let err = remove_local_worktree_via_shell(
            &worktrees,
            &BranchShell,
            Path::new("/home/dev/repo"),
            Path::new(WORKTREE),
            false,
        )
        .await
        .expect_err("reappeared worktree must be refused");

        // Then it refuses without removing anything
        assert_eq!(err, super::close_task::reappeared());
        assert_eq!(scripted.removals(), Vec::<String>::new());
    }
}
