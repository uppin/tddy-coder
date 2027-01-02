//! The real git and GitHub behind the land and propagate engines (`#workqueue` 14/14): every git
//! operation runs in the worktree that holds the item's branch, and GitHub is reached as the
//! project's account.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use std::sync::Arc;
use tddy_changeset_format::changeset::{MergeMethod, WorkItem, WorkQueue};
use tddy_git_api::api::batch_mode_ssh_command;
use tddy_projects::project_storage::ProjectData;
use tddy_work_queue_api::api::engine::WorkQueueEngine;
use tddy_work_queue_api::api::landing::{EngineError, LocalBranchState, QueueGit, QueueGithub};
use tddy_worktree_service_rules::session_git_ops::{GitOp, PushIdentity};
use tddy_worktree_service_rules::session_target::SessionTarget;

use super::super::super::work_queue_tools::WorkQueueGithub;
use super::{git, project_push_token, GitEnv};

/// One queue's git and GitHub, for the engines.
pub(crate) struct DaemonQueueWorld<'a> {
    env: &'a GitEnv,
    queue: WorkQueue,
    project: ProjectData,
    repo_root: PathBuf,
    remote: String,
    gh: Box<dyn WorkQueueGithub>,
    engine: Arc<dyn WorkQueueEngine>,
}

fn failed(why: String) -> EngineError {
    EngineError(why)
}

impl<'a> DaemonQueueWorld<'a> {
    pub(crate) fn new(env: &'a GitEnv) -> Result<Self, String> {
        let project = env.project()?;
        let repo_root = PathBuf::from(&project.main_repo_path);
        let remote = env.remote_name(&project, &repo_root);
        Ok(Self {
            queue: env.stack()?,
            gh: env.github_client()?,
            engine: env.engine.get()?,
            env,
            project,
            repo_root,
            remote,
        })
    }

    pub(crate) fn queue(&self) -> &WorkQueue {
        &self.queue
    }

    pub(crate) fn github(&self) -> &dyn WorkQueueGithub {
        &*self.gh
    }

    pub(crate) fn remote(&self) -> &str {
        &self.remote
    }

    pub(crate) fn project(&self) -> &ProjectData {
        &self.project
    }

    pub(crate) fn engine(&self) -> &dyn WorkQueueEngine {
        self.engine.as_ref()
    }

    fn item_on(&self, branch: &str) -> Result<&WorkItem, EngineError> {
        self.queue
            .nodes
            .iter()
            .find(|item| item.branch.as_deref() == Some(branch))
            .ok_or_else(|| failed(format!("no work item owns branch '{branch}'")))
    }

    /// The worktree holding `branch`.
    fn worktree_of(&self, branch: &str) -> Result<PathBuf, EngineError> {
        self.env
            .worktree_for(self.item_on(branch)?, &self.repo_root)
            .map_err(failed)
    }

    fn remote_ref(&self, branch: &str) -> String {
        format!("{}/{branch}", self.remote)
    }

    fn git_in_repo(&self, args: &[&str]) -> Result<String, EngineError> {
        git(&self.env.git, &self.repo_root, args).map_err(failed)
    }
}

/// The queue fetch (`#key-unlock` 5/7): settles `remote`'s SSH key through the env's gate, asking
/// who the env names, then fetches in batch mode — the configured `git.ssh_command`'s options
/// kept. With no gate on the env, fetches as before.
pub(crate) async fn fetch_the_queue_remote(
    env: &GitEnv,
    repo_root: &Path,
    remote: &str,
) -> Result<(), String> {
    let Some(gate) = env.git_key_gate.as_ref() else {
        return git(&env.git, repo_root, &["fetch", "--quiet", remote]).map(drop);
    };
    let Some(worktrees) = env.worktrees.as_ref() else {
        return Err(
            tddy_worktree_service_rules::removal::no_worktree_operations(&format!(
                "the settling of {remote}'s SSH key"
            ))
            .message()
            .to_string(),
        );
    };
    worktrees
        .settle_the_remote_key(
            &(env.git)().map_err(|e| e.to_string())?,
            gate.as_ref(),
            repo_root,
            remote,
            &env.os_user,
            env.key_asking.clone(),
        )
        .await
        .map_err(|e| e.0)?;
    let output = (env.git)()
        .map_err(|e| e.to_string())?
        .command()
        .args(["fetch", "--quiet", remote])
        .current_dir(repo_root)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env(
            "GIT_SSH_COMMAND",
            batch_mode_ssh_command(env.configured_ssh.as_deref()),
        )
        .output()
        .map_err(|e| format!("git fetch {remote} in {}: {e}", repo_root.display()))?;
    if !output.status.success() {
        return Err(format!(
            "git fetch {remote} in {}: {}",
            repo_root.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

#[async_trait]
impl QueueGit for DaemonQueueWorld<'_> {
    async fn fetch(&self) -> Result<(), EngineError> {
        fetch_the_queue_remote(self.env, &self.repo_root, &self.remote)
            .await
            .map_err(failed)
    }

    async fn local_branch_state(&self, branch: &str) -> Result<LocalBranchState, EngineError> {
        let worktree = self.worktree_of(branch)?;
        if !self.env.dirty_paths(&worktree).map_err(failed)?.is_empty() {
            return Ok(LocalBranchState::Dirty);
        }
        let remote_ref = self.remote_ref(branch);
        if self
            .git_in_repo(&["rev-parse", "--verify", "--quiet", &remote_ref])
            .is_err()
        {
            return Ok(LocalBranchState::Unpublished);
        }
        let counts = self.git_in_repo(&[
            "rev-list",
            "--left-right",
            "--count",
            &format!("{branch}...{remote_ref}"),
        ])?;
        let mut numbers = counts
            .split_whitespace()
            .map(|n| n.parse::<u32>().unwrap_or(0));
        let (ahead, behind) = (numbers.next().unwrap_or(0), numbers.next().unwrap_or(0));
        Ok(match (ahead, behind) {
            (0, 0) => LocalBranchState::InSync,
            (_, 0) => LocalBranchState::Unpushed,
            (0, _) => LocalBranchState::Unpulled,
            _ => LocalBranchState::Diverged,
        })
    }

    async fn inbox_count(&self, branch: &str, onto: &str) -> Result<u32, EngineError> {
        let range = format!("{}..{}", self.remote_ref(branch), self.remote_ref(onto));
        self.git_in_repo(&["rev-list", "--count", &range])?
            .parse()
            .map_err(|e| failed(format!("git rev-list --count {range}: {e}")))
    }

    async fn predicted_conflicts(
        &self,
        branch: &str,
        onto: &str,
    ) -> Result<Vec<String>, EngineError> {
        let worktree = self.worktree_of(branch)?;
        super::node_ops::merge_tree_conflicts(
            &self.env.git,
            &worktree,
            branch,
            &self.remote_ref(onto),
        )
        .map_err(failed)
    }

    async fn tip(&self, branch: &str) -> Result<String, EngineError> {
        self.git_in_repo(&["rev-parse", &format!("refs/heads/{branch}")])
    }

    async fn rebase_onto(&self, branch: &str, onto: &str) -> Result<(), EngineError> {
        if let Some(session_id) = self.env.is_running(self.item_on(branch)?) {
            return Err(failed(format!(
                "session {session_id} is running: stop it before its branch is rebased"
            )));
        }
        let base_ref = self.remote_ref(onto);
        let worktree = self.worktree_of(branch)?;
        // The fork point is read, never invented: rebasing from a guessed base replays the wrong
        // commits.
        let old_base = self
            .engine
            .merge_base(
                &(self.env.git)().map_err(|e| failed(e.to_string()))?,
                &worktree,
                branch,
                &base_ref,
            )
            .map_err(|e| {
                failed(format!(
                    "the fork point of {branch} on {onto} is unknown: {e}"
                ))
            })?;
        self.engine
            .rebase_onto(
                &(self.env.git)().map_err(|e| failed(e.to_string()))?,
                &*self.env.host_git,
                &self.repo_root,
                &base_ref,
                &old_base,
                branch,
            )
            .map_err(|e| failed(format!("rebase of {branch} onto {onto} failed: {e}")))
    }

    async fn push_with_lease(&self, branch: &str, _expected_sha: &str) -> Result<(), EngineError> {
        let item = self.item_on(branch)?;
        let worktree = self.worktree_of(branch)?;
        // Pushed as the project's account or not at all — never with whatever credentials the
        // host happens to hold.
        let token = project_push_token(
            &self.project,
            &self.env.identity,
            &self.env.github_cli,
            &self.env.os_user,
        )
        .map(Some)
        .map_err(|e| {
            failed(format!(
                "{branch} is not pushed: the project's account: {e}"
            ))
        })?;
        let identity = PushIdentity {
            env: Vec::new(),
            remote_name: Some(self.remote.clone()),
            account_token: token,
        };
        let target = SessionTarget {
            session_id: item.session_id.clone().unwrap_or_default(),
            project_id: self.env.project_id.clone(),
            worktree: Some(worktree),
            branch: branch.to_string(),
            base_ref: self.remote_ref(branch),
            is_active: false,
            codebase: None,
        };
        self.env
            .git_op_runner(&format!("the push of {branch}"))
            .map_err(failed)?
            .run_git_op(
                &(self.env.git)().map_err(|e| failed(e.to_string()))?,
                &target,
                GitOp::Push {
                    force_with_lease: true,
                },
                &identity,
            )
            .map(drop)
            .map_err(|e| {
                failed(format!(
                    "force-push of {branch} to {} failed: {e}",
                    self.remote
                ))
            })
    }
}

#[async_trait]
impl QueueGithub for DaemonQueueWorld<'_> {
    async fn merge(&self, number: u64) -> Result<String, EngineError> {
        self.gh
            .merge_pr(number)
            .map_err(|e| failed(format!("merge of #{number} failed: {e}")))
    }

    async fn merge_with(&self, number: u64, method: MergeMethod) -> Result<String, EngineError> {
        self.gh
            .merge_pr_with(number, method.as_github())
            .map_err(|e| {
                failed(format!(
                    "merge of #{number} by {} failed: {e}",
                    method.as_github()
                ))
            })
    }

    async fn retarget(&self, number: u64, base: &str) -> Result<(), EngineError> {
        self.gh
            .patch_pr_base(number, base)
            .map_err(|e| failed(format!("retargeting #{number} to {base} failed: {e}")))
    }
}
