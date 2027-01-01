//! The branch a cancelled start cut, and its removal (`#start-parity` 4/9).
//!
//! A start that resolves to `new_branch_from_base` cuts a branch of its own in its project's
//! repository, with `git worktree add -b`. A cancel removes the session that start made, and the
//! branch goes with it: a branch left behind would outlive the start that was cancelled. A start on
//! `work_on_selected_branch` cuts no branch, and a branch it works on is never deleted.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use tddy_git_exec_contract::GitResolver;

use tddy_remote_shell::RemoteShell;

use tddy_core::BranchWorktreeIntent;
use tddy_rpc::Status;
use tddy_session_split::service_util;

use crate::launch_ports::LaunchSessions;

/// A branch a start cut in its project's repository, and the repository it was cut in.
pub(crate) struct CutBranch {
    /// The git that deletes the branch when this daemon runs git itself.
    git: GitResolver,
    repo_root: PathBuf,
    pub(crate) branch: String,
    /// The session's user's shell on a supervised host, where the repository is that user's and
    /// its git runs as them, through the supervisor. `None`: this daemon runs git itself.
    as_user: Option<Arc<dyn RemoteShell>>,
}

impl LaunchSessions {
    /// The branch the session `session_id` cut for itself, read from its changeset. Read before the
    /// session's directory is removed, since the changeset is the only record of the branch.
    ///
    /// `None` when the session cut none: its changeset did not resolve to `new_branch_from_base`, or
    /// it has no worktree of its own under the project's `.worktrees` (a client's checkout is never
    /// cut, so a branch named there is never ours to delete).
    ///
    /// Keyed by `os_user` rather than a session token, so an operator start, which carries none, is
    /// undone the same way as a caller's.
    pub(crate) async fn branch_a_start_cut_as(
        &self,
        os_user: &str,
        session_id: &str,
        project_id: &str,
    ) -> Result<Option<CutBranch>, Status> {
        let sessions_base = tddy_daemon_kernel::user_paths::sessions_base_for_user(
            os_user,
            Some(&self.tddy_data_dir),
        )
        .ok_or_else(|| Status::internal("could not resolve sessions path"))?;
        let session_dir =
            tddy_core::session_lifecycle::unified_session_dir_path(&sessions_base, session_id);
        let changeset = tddy_core::read_changeset_on(&*self.fs, &session_dir).map_err(|e| {
            Status::internal(format!(
                "the changeset of session {session_id} could not be read: {e}"
            ))
        })?;
        let intent = changeset
            .workflow
            .as_ref()
            .and_then(|w| w.branch_worktree_intent);
        let branch = changeset
            .branch
            .as_deref()
            .map(str::trim)
            .filter(|b| !b.is_empty());
        let cut_its_own_worktree = changeset.worktree.as_deref().is_some_and(|w| {
            tddy_session_activity_rules::managed_worktree::is_daemon_managed_worktree(Path::new(w))
        });
        if intent != Some(BranchWorktreeIntent::NewBranchFromBase) || !cut_its_own_worktree {
            return Ok(None);
        }
        let Some(branch) = branch else {
            return Ok(None);
        };
        let (_, project) = service_util::find_registered_project(
            &tddy_projects::project_storage::FileProjectStore::new(self.fs.clone()),
            &tddy_daemon_kernel::user_paths::OsUserDirs,
            &self.tddy_data_dir,
            os_user,
            project_id,
        )?;
        Ok(Some(CutBranch {
            git: Arc::clone(&self.git),
            repo_root: service_util::project_repo_root_for_user(
                &self.fs,
                &*self.host_git()?,
                &project,
                os_user,
            )
            .await?,
            branch: branch.to_string(),
            as_user: crate::cli_agent_steps::conversation::session_user_shell(&self.fs, os_user),
        }))
    }
}

impl CutBranch {
    /// Force-deletes the branch. Called once the session's worktree is gone: git refuses a branch
    /// still checked out in any worktree, so a branch another session uses is protected by git, and a
    /// failure here is returned, never worked around.
    ///
    /// A branch already absent is the state this asks for, and is not an error.
    pub(crate) async fn delete(&self) -> Result<(), String> {
        match &self.as_user {
            Some(shell) => self.delete_as_the_user(shell.as_ref()).await,
            None => self.delete_here(),
        }
    }

    /// [`Self::delete`] by the user's git, through their shell.
    async fn delete_as_the_user(&self, shell: &dyn RemoteShell) -> Result<(), String> {
        use tddy_core::ssh_exec::shell_single_quote as quote;
        let refname = format!("refs/heads/{}", self.branch);
        let git = format!("git -C {}", quote(&self.repo_root.to_string_lossy()));
        let run = |command: String| async move {
            shell
                .exec(tddy_remote_shell::ExecRequest::new(command))
                .await
                .map_err(|e| e.to_string())
        };
        let present = run(format!(
            "{git} show-ref --verify --quiet {}",
            quote(&refname)
        ))
        .await?;
        match present.status {
            0 => {}
            1 => {
                log::info!(
                    "cancelled start: branch {} is already absent from {}",
                    self.branch,
                    self.repo_root.display()
                );
                return Ok(());
            }
            other => {
                return Err(format!(
                    "git show-ref {refname} in {} exited with {other}",
                    self.repo_root.display()
                ))
            }
        }
        let deleted = run(format!("{git} branch -D {}", quote(&self.branch))).await?;
        if deleted.status != 0 {
            return Err(String::from_utf8_lossy(&deleted.stderr).trim().to_string());
        }
        log::info!(
            "cancelled start: deleted branch {} from {} as its user",
            self.branch,
            self.repo_root.display()
        );
        Ok(())
    }

    /// [`Self::delete`] by this daemon's own git.
    fn delete_here(&self) -> Result<(), String> {
        let refname = format!("refs/heads/{}", self.branch);
        let git = (self.git)().map_err(|e| e.to_string())?;
        let present = git
            .command()
            .current_dir(&self.repo_root)
            .args(["show-ref", "--verify", "--quiet", &refname])
            .status()
            .map_err(|e| format!("git show-ref: {e}"))?;
        match present.code() {
            Some(0) => {}
            Some(1) => {
                log::info!(
                    "cancelled start: branch {} is already absent from {}",
                    self.branch,
                    self.repo_root.display()
                );
                return Ok(());
            }
            other => {
                return Err(format!(
                    "git show-ref {refname} in {} exited with {other:?}",
                    self.repo_root.display()
                ))
            }
        }
        let out = git
            .command()
            .current_dir(&self.repo_root)
            .args(["branch", "-D", &self.branch])
            .output()
            .map_err(|e| format!("git branch -D: {e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        log::info!(
            "cancelled start: deleted branch {} from {}",
            self.branch,
            self.repo_root.display()
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;
    use tddy_remote_shell_testing::{ExecOutput, InMemoryShell};

    const THE_USERS_REPO: &str = "/mnt/data/Code/tddy-coder";

    /// The user's shell on a supervised host, holding the branch a cancelled start cut.
    fn the_users_shell_holding_the_branch() -> InMemoryShell {
        let shell = InMemoryShell::new("os-user");
        shell.answers_when(|request| {
            (request.command.contains("show-ref") || request.command.contains("branch -D"))
                .then(|| ExecOutput::succeeded(""))
        });
        shell
    }

    #[tokio::test]
    async fn a_supervised_users_cut_branch_is_deleted_by_that_user() {
        // Given the branch a cancelled start cut in a supervised user's repository
        let users_shell = the_users_shell_holding_the_branch();
        let cut = CutBranch {
            git: Arc::new(|| Ok(tddy_workspace_bins::git_stub::git_program())),
            repo_root: PathBuf::from(THE_USERS_REPO),
            branch: "feature/cancelled-start".to_string(),
            as_user: Some(Arc::new(users_shell.clone())),
        };

        // When it is deleted
        let deleted = cut.delete().await;

        // Then the user's git found it and deleted it, in that repository
        assert_eq!(
            (deleted, users_shell.commands_run()),
            (
                Ok(()),
                vec![
                    format!(
                        "git -C '{THE_USERS_REPO}' show-ref --verify --quiet \
                         'refs/heads/feature/cancelled-start'"
                    ),
                    format!("git -C '{THE_USERS_REPO}' branch -D 'feature/cancelled-start'"),
                ]
            )
        );
    }

    #[tokio::test]
    async fn a_supervised_users_branch_already_gone_is_not_an_error() {
        // Given a branch the user's repository no longer holds
        let users_shell = InMemoryShell::new("os-user");
        users_shell.answers_when(|request| {
            request
                .command
                .contains("show-ref")
                .then(|| ExecOutput::exited(1, ""))
        });
        let cut = CutBranch {
            git: Arc::new(|| Ok(tddy_workspace_bins::git_stub::git_program())),
            repo_root: PathBuf::from(THE_USERS_REPO),
            branch: "feature/cancelled-start".to_string(),
            as_user: Some(Arc::new(users_shell.clone())),
        };

        // When it is deleted
        let deleted = cut.delete().await;

        // Then that is the state asked for, and nothing is deleted
        assert_eq!((deleted, users_shell.commands_run().len()), (Ok(()), 1));
    }
}
