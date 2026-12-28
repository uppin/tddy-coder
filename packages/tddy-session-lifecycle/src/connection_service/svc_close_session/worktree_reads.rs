use std::path::Path;
use tddy_remote_shell::RemoteShell;
use tddy_service::proto::session::CloseSessionCommit;
use tddy_service::proto::session::CloseSessionDirtyFile;
use tddy_service::proto::session::CloseSessionWorktree;
use tddy_session_split::service_util::supervised_shell_for_user;
use tddy_worktree_service::target_worktrees::{
    force_remove_worktree_via_shell, target_path_is_present,
};
use tddy_worktree_service::worktree_loss::{
    read_local_worktree_loss, read_target_worktree_loss, WorktreeLoss,
};
use tddy_worktree_service::worktree_sync::DirtyChange;
use tddy_worktree_service::worktrees::path_is_present_on;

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
    match target_path_is_present(shell, worktree).await {
        Err(refusal) => (unavailable(view, refusal.message().to_string()), false),
        Ok(false) => (
            CloseSessionWorktree {
                branch: recorded_branch(fs, session_dir),
                ..view
            },
            false,
        ),
        Ok(true) => match read_target_worktree_loss(shell, worktree, base).await {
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
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    path: &Path,
    base: Option<&str>,
    session_dir: &Path,
    os_user: &str,
) -> (CloseSessionWorktree, bool) {
    if let Some(shell) = supervised_shell_for_user(fs, os_user) {
        return read_host_worktree_via_shell(&shell, fs, path, base, session_dir).await;
    }
    // Only "no such file" is gone: a worktree that cannot be looked at is never read as one
    // that holds nothing.
    match path_is_present_on(&**fs, path) {
        Ok(true) => (read_local_worktree(path, base).await, true),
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
    let there = target_path_is_present(shell, worktree_str)
        .await
        .map_err(|refusal| refusal.message().to_string())?;
    if there && !planned_present {
        return Err(close_task::reappeared());
    }
    let already_gone = !there;
    force_remove_worktree_via_shell(shell, repo_str, worktree_str)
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
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    os_user: &str,
    session_worktree: &Path,
    root: &Path,
) -> Result<String, String> {
    if let Some(shell) = supervised_shell_for_user(
        &(std::sync::Arc::new(tddy_fs::DiskFs) as std::sync::Arc<dyn tddy_fs::Fs>),
        os_user,
    ) {
        let repo_str = session_worktree
            .to_str()
            .ok_or_else(|| format!("{} is not valid UTF-8", session_worktree.display()))?;
        let root_str = root
            .to_str()
            .ok_or_else(|| format!("{} is not valid UTF-8", root.display()))?;
        force_remove_worktree_via_shell(&shell, repo_str, root_str)
            .await
            .map(|()| "removed; it recorded no base ref".to_string())
            .map_err(|refusal| refusal.message().to_string())
    } else {
        let (repo, root) = (session_worktree.to_path_buf(), root.to_path_buf());
        let git = tddy_git_exec::resolved_git_program().map_err(|e| e.to_string())?;
        let fs = std::sync::Arc::clone(fs);
        tokio::task::spawn_blocking(move || {
            tddy_worktree_service::worktrees::force_remove_worktree_under_repo(
                &git, &*fs, &repo, &root,
            )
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
    shell: &dyn RemoteShell,
    directory: &Path,
) -> Result<Vec<String>, String> {
    let dir_str = directory
        .to_str()
        .ok_or_else(|| format!("{} is not valid UTF-8", directory.display()))?;
    let present = target_path_is_present(shell, dir_str)
        .await
        .map_err(|refusal| refusal.message().to_string())?;
    if !present {
        return Ok(Vec::new());
    }
    let quoted_dir = tddy_core::shell_single_quote(dir_str);
    let command =
        format!("for p in {quoted_dir}/*; do [ -d \"$p\" ] && printf '%s\\n' \"${{p##*/}}\"; done");
    let out = shell
        .exec(tddy_remote_shell::ExecRequest::new(command))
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
pub(super) async fn read_local_worktree(path: &Path, base: Option<&str>) -> CloseSessionWorktree {
    let view = CloseSessionWorktree::default();
    let (worktree, base) = (path.to_path_buf(), base.map(str::to_string));
    let git = match tddy_git_exec::resolved_git_program() {
        Ok(git) => git,
        Err(error) => return unavailable(view, error.to_string()),
    };
    let read = tokio::task::spawn_blocking(move || {
        read_local_worktree_loss(&git, &worktree, base.as_deref())
            .map(|loss| (loss, local_branch(&worktree)))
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
fn local_branch(worktree: &Path) -> String {
    tddy_git_exec::git_command()
        .map_err(std::io::Error::from)
        .and_then(|mut git| {
            git.arg("-C")
                .arg(worktree)
                .args(["symbolic-ref", "--short", "-q", "HEAD"])
                .output()
        })
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_default()
}

/// The branch checked out in `worktree` on a target; empty on a detached `HEAD`.
pub(super) async fn target_branch(
    shell: &dyn tddy_remote_shell::RemoteShell,
    worktree: &str,
) -> String {
    let command = format!(
        "git -C {} symbolic-ref --short -q HEAD",
        tddy_core::shell_single_quote(worktree)
    );
    match shell
        .exec(tddy_remote_shell::ExecRequest::new(command))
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
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    use async_trait::async_trait;
    use tddy_remote_shell::{
        ExecOutput, ExecRequest, InteractiveCommand, InteractiveExit, RemoteShell,
        RemoteShellError, ShellAddress, StreamedExec,
    };

    use super::{read_host_worktree_via_shell, remove_local_worktree_via_shell};

    type Responder = Box<dyn Fn(&str) -> ExecOutput + Send + Sync>;

    struct ScriptedShell {
        commands: Mutex<Vec<String>>,
        responder: Responder,
    }

    impl ScriptedShell {
        fn new<F>(f: F) -> Self
        where
            F: Fn(&str) -> ExecOutput + Send + Sync + 'static,
        {
            Self {
                commands: Mutex::new(Vec::new()),
                responder: Box::new(f),
            }
        }

        fn commands(&self) -> Vec<String> {
            self.commands.lock().unwrap().clone()
        }
    }

    #[async_trait]
    impl RemoteShell for ScriptedShell {
        fn address(&self) -> ShellAddress {
            ShellAddress::new("os-user", "testuser")
        }

        async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
            self.commands.lock().unwrap().push(request.command.clone());
            Ok((self.responder)(&request.command))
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

    #[tokio::test]
    async fn read_host_worktree_via_shell_reads_presence_loss_and_branch_through_user_shell() {
        // Given a worktree that exists on disk and has one modified file plus one unpushed commit
        let session_dir = tempfile::tempdir().unwrap();
        let shell = ScriptedShell::new(|cmd| {
            if cmd.contains("echo present") {
                ExecOutput::succeeded(b"present\n".to_vec())
            } else if cmd.contains("--porcelain") {
                ExecOutput::succeeded(b" M src/lib.rs\0".to_vec())
            } else if cmd.contains("--count") {
                ExecOutput::succeeded(b"1\n".to_vec())
            } else if cmd.contains("%H%x1f%s") {
                ExecOutput::succeeded(b"abc1234\x1fAdd feature\n".to_vec())
            } else if cmd.contains("symbolic-ref --short") {
                ExecOutput::succeeded(b"feat/as-user\n".to_vec())
            } else {
                ExecOutput::succeeded(Vec::new())
            }
        });

        // When the close preview reads the worktree through the user's shell
        let (view, present) = read_host_worktree_via_shell(
            &shell,
            &tddy_fs_testing::disk_fs(),
            Path::new("/home/dev/repo/.worktrees/wt-1"),
            Some("origin/master"),
            session_dir.path(),
        )
        .await;

        // Then presence, branch, dirty file, and unpushed commit come back from the shell
        assert!(present, "worktree must be reported present");
        assert_eq!(view.unavailable_reason, "");
        assert_eq!(view.branch, "feat/as-user");
        assert_eq!(view.dirty_files.len(), 1);
        assert_eq!(view.dirty_files[0].path, "src/lib.rs");
        assert_eq!(view.unpushed_commit_count, 1);
        assert_eq!(view.unpushed_commits.len(), 1);
        assert_eq!(view.unpushed_commits[0].subject, "Add feature");
        let joined = shell.commands().join("\n");
        assert!(
            joined.contains("symbolic-ref --short") && joined.contains("--porcelain"),
            "all git reads must run through the user shell:\n{joined}"
        );
    }

    #[tokio::test]
    async fn remove_local_worktree_via_shell_removes_and_prunes_through_user_shell() {
        // Given a worktree that disappears once git worktree remove --force runs
        let removed = Arc::new(AtomicBool::new(false));
        let seen = Arc::clone(&removed);
        let shell = ScriptedShell::new(move |cmd| {
            if cmd.contains("worktree remove --force") {
                seen.store(true, Ordering::SeqCst);
            }
            if cmd.contains("echo present") {
                if seen.load(Ordering::SeqCst) {
                    ExecOutput::succeeded(b"absent\n".to_vec())
                } else {
                    ExecOutput::succeeded(b"present\n".to_vec())
                }
            } else {
                ExecOutput::succeeded(Vec::new())
            }
        });

        // When the close task removes the worktree through the user's shell
        let note = remove_local_worktree_via_shell(
            &shell,
            Path::new("/home/dev/repo"),
            Path::new("/home/dev/repo/.worktrees/wt-1"),
            true,
        )
        .await
        .expect("removal via user shell must succeed");

        // Then git remove and prune ran via the shell and removal reports "removed"
        assert_eq!(note, "removed");
        let joined = shell.commands().join("\n");
        assert!(
            joined.contains(
                "git -C '/home/dev/repo' worktree remove --force '/home/dev/repo/.worktrees/wt-1'"
            ) && joined.contains("git -C '/home/dev/repo' worktree prune"),
            "git remove and prune must run through the user shell:\n{joined}"
        );
    }

    #[tokio::test]
    async fn remove_local_worktree_via_shell_refuses_worktree_that_reappeared_since_preview() {
        // Given a worktree that was absent at preview (`planned_present = false`) but is now present
        let shell = ScriptedShell::new(|cmd| {
            if cmd.contains("echo present") {
                ExecOutput::succeeded(b"present\n".to_vec())
            } else {
                ExecOutput::succeeded(Vec::new())
            }
        });

        // When the close task attempts removal
        let err = remove_local_worktree_via_shell(
            &shell,
            Path::new("/home/dev/repo"),
            Path::new("/home/dev/repo/.worktrees/wt-1"),
            false,
        )
        .await
        .expect_err("reappeared worktree must be refused");

        // Then it refuses without running git worktree remove
        assert_eq!(err, super::close_task::reappeared());
        let joined = shell.commands().join("\n");
        assert!(
            !joined.contains("worktree remove"),
            "must not run git worktree remove when refusing:\n{joined}"
        );
    }
}
