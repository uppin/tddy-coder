use serde_json::Value;

use tddy_github_api::api::pr_api::owner_repo_from_remote_url;
use tddy_worktree_service_rules::session_git_ops::GitOp;

use tddy_worktree_service_rules::session_git_ops::PushIdentity;

use tddy_changeset_format::changeset::GithubPrStatus;

use tddy_worktree_service_rules::session_target::SessionTarget;

use tddy_changeset_format::changeset::WorkItem;

use super::super::work_queue_tools::WorkQueueGithub;

use tddy_projects::project_storage::find_project_on;

use tddy_changeset_format::changeset::WorkQueue;

use tddy_projects::project_storage::ProjectData;

use std::path::Path;

use super::super::work_queue_tools::RecordingGithubClient;
use super::super::work_queue_tools::{attached_github, AttachedEngine, AttachedGithub};

use std::sync::Arc;

use tddy_host_service_api::api::github_cli::HostGithubCli;

use tddy_session_lifecycle::connection_service::session_acting_identity::SessionAccountAccess;

use std::path::PathBuf;

use tddy_changeset_format::changeset::MergeMethod;
use tddy_changeset_format::work_queue_store::WorkQueueStore;

pub(crate) enum GitWork {
    Merge {
        node_id: String,
        merge_method: MergeMethod,
    },
    Close {
        node_id: String,
    },
    Repoint {
        node_id: String,
        new_base: Option<String>,
    },
    SetParents {
        node_id: String,
        parents: Vec<String>,
    },
    ResolveConflicts {
        node_id: String,
    },
    Propagate {
        item_id: String,
        force: bool,
    },
    Land {
        from_wave: u32,
        to_wave: u32,
        held_up: std::collections::HashMap<String, (String, String)>,
        merge_method: MergeMethod,
    },
}

pub(crate) struct GitEnv {
    /// The filesystem port the project's row is read through.
    pub(crate) fs: Arc<dyn tddy_fs_contract::Fs>,
    /// The git the queue's git steps run, resolved at each use.
    pub(crate) git: tddy_git_exec_contract::GitResolver,
    /// The host's git operations.
    pub(crate) host_git: Arc<dyn tddy_git_api::api::HostGit>,
    pub(crate) store: WorkQueueStore,
    pub(crate) projects_dir: PathBuf,
    pub(crate) project_id: String,
    pub(crate) queue_id: String,
    pub(crate) records: Vec<tddy_worktree_service_rules::session_target::TargetRecord>,
    pub(crate) os_user: String,
    pub(crate) identity: SessionAccountAccess,
    pub(crate) github_cli: Arc<dyn HostGithubCli>,
    pub(crate) clients: AttachedGithub,
    /// Where landings, propagations and refusals are published for the queue's owner, and by whom
    /// (`#workqueue` 14/14); `None` publishes nothing.
    pub(crate) activity: Option<crate::work_queue::move_activity::ActivitySink>,
    /// Settles the queue fetch's SSH key before git runs, asking who [`Self::key_asking`] names
    /// (`#key-unlock` 5/7); `None` fetches as before.
    pub(crate) git_key_gate:
        Option<Arc<dyn tddy_worktree_service_api::api::git_key_gate::GitKeyGate>>,
    /// The host's worktree operations, which settle that key; `None` refuses a fetch that needs it.
    pub(crate) worktrees:
        Option<Arc<dyn tddy_worktree_service_api::api::host_worktrees::HostWorktrees>>,
    /// What runs a push of a node's worktree; `None` refuses it by name.
    pub(crate) git_ops:
        Option<Arc<dyn tddy_worktree_service_api::api::session_git_ops::SessionGitOpRunner>>,
    /// Who the fetch's key is settled for: the calling session's owner, or nobody.
    pub(crate) key_asking: tddy_worktree_service_api::api::git_key_gate::KeyAsking,
    /// The daemon's configured `git.ssh_command`, which the settled fetch's batch-mode ssh keeps.
    pub(crate) configured_ssh: Option<String>,
    /// What runs the engines' operations.
    pub(crate) engine: AttachedEngine,
}

pub(super) fn git(
    program: &tddy_git_exec_contract::GitResolver,
    dir: &Path,
    args: &[&str],
) -> Result<String, String> {
    let output = program()
        .map_err(|e| e.to_string())?
        .command()
        .args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|e| format!("git {} in {}: {e}", args.join(" "), dir.display()))?;
    if !output.status.success() {
        return Err(format!(
            "git {} in {}: {}",
            args.join(" "),
            dir.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// The token of the project's GitHub account: the host's `gh` login for a Local gh project,
/// else `resolve` — the vault resolution the caller closes over.
fn project_token_resolving(
    project: &ProjectData,
    github_cli: &dyn HostGithubCli,
    os_user: &str,
    resolve: impl FnOnce() -> Result<String, String>,
) -> Result<String, String> {
    if project.local_gh {
        tddy_agent_launch::session_acting_identity::local_gh_github_token(
            github_cli,
            os_user,
            &project.git_url,
        )
    } else {
        resolve()
    }
}

/// The project's account token for GitHub API calls — token-only, so a record that predates the
/// provider identifiers still answers.
pub(super) fn project_token(
    project: &ProjectData,
    identity: &SessionAccountAccess,
    github_cli: &dyn HostGithubCli,
    os_user: &str,
) -> Result<String, String> {
    project_token_resolving(project, github_cli, os_user, || {
        identity
            .acting_token(&project.accounts)
            .map(|acting| acting.token)
            .map_err(|refusal| refusal.to_string())
    })
}

/// The project's account token for pushing — the paired resolution, so the pusher is an account
/// with a commit identity, derived and persisted on first use when the record predates the
/// identifiers.
pub(super) fn project_push_token(
    project: &ProjectData,
    identity: &SessionAccountAccess,
    github_cli: &dyn HostGithubCli,
    os_user: &str,
) -> Result<String, String> {
    project_token_resolving(project, github_cli, os_user, || {
        identity
            .acting_identity(&project.accounts)
            .map(|acting| acting.token)
            .map_err(|refusal| refusal.to_string())
    })
}

impl GitEnv {
    pub(crate) fn stack(&self) -> Result<WorkQueue, String> {
        self.store
            .read(&self.project_id, &self.queue_id)
            .map(|record| record.stack)
            .map_err(|e| e.to_string())
    }

    pub(crate) fn project(&self) -> Result<ProjectData, String> {
        find_project_on(self.fs.as_ref(), &self.projects_dir, &self.project_id)
            .map_err(|e| format!("project {} could not be read: {e:#}", self.project_id))?
            .ok_or_else(|| format!("project {} is not registered on this host", self.project_id))
    }

    pub(crate) fn github_client(&self) -> Result<Box<dyn WorkQueueGithub>, String> {
        let project = self.project()?;
        let repo = owner_repo_from_remote_url(&project.git_url).ok_or_else(|| {
            format!(
                "project {} names no GitHub repository: its git url is {:?}",
                project.project_id, project.git_url
            )
        })?;
        let token = project_token(&project, &self.identity, &self.github_cli, &self.os_user)?;
        let client = attached_github(&self.clients)?.client_for(&repo, &token);
        Ok(if project.local_gh {
            // The host's `gh` token, not the vault's: its 401 says nothing about the sign-in.
            client
        } else {
            RecordingGithubClient::wrap_vault_client(client, self.identity.clone())
        })
    }

    pub(crate) fn remote_name(&self, project: &ProjectData, repo_root: &Path) -> String {
        if let Some(remote) = project
            .remote_name
            .as_deref()
            .filter(|name| !name.trim().is_empty())
        {
            return remote.to_string();
        }
        let remotes = git(&self.git, repo_root, &["remote"]).unwrap_or_default();
        let names: Vec<&str> = remotes
            .lines()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .collect();
        if names.contains(&"origin") {
            "origin".to_string()
        } else {
            names
                .first()
                .map(|name| name.to_string())
                .unwrap_or_else(|| "origin".to_string())
        }
    }

    pub(crate) fn default_branch(&self, project: &ProjectData) -> String {
        project_default_branch(
            &self.git,
            &*self.host_git,
            &self.fs,
            &self.projects_dir,
            project,
        )
    }

    pub(crate) fn target_for(&self, node: &WorkItem) -> Option<SessionTarget> {
        let session_id = node.session_id.as_deref()?;
        self.records
            .iter()
            .find(|record| record.session_id == session_id)
            .map(|record| SessionTarget {
                session_id: record.session_id.clone(),
                project_id: record.project_id.clone(),
                worktree: record.worktree.clone(),
                branch: record.branch.clone(),
                base_ref: record.base_ref.clone(),
                is_active: record.is_active,
                codebase: record.codebase.clone(),
            })
    }

    pub(crate) fn is_running(&self, node: &WorkItem) -> Option<String> {
        let target = self.target_for(node)?;
        target.is_active.then_some(target.session_id.clone())
    }

    pub(crate) fn worktree_for(
        &self,
        node: &WorkItem,
        repo_root: &Path,
    ) -> Result<PathBuf, String> {
        let branch = node
            .branch
            .as_deref()
            .ok_or_else(|| format!("node '{}' owns no branch yet", node.node_id))?;
        if let Some(worktree) = self.target_for(node).and_then(|target| target.worktree) {
            if git(&self.git, &worktree, &["rev-parse", "--abbrev-ref", "HEAD"])
                .ok()
                .as_deref()
                == Some(branch)
            {
                return Ok(worktree);
            }
        }
        let listing = git(&self.git, repo_root, &["worktree", "list", "--porcelain"])?;
        let mut current: Option<PathBuf> = None;
        for line in listing.lines() {
            if let Some(path) = line.strip_prefix("worktree ") {
                current = Some(PathBuf::from(path.trim()));
            } else if line
                .strip_prefix("branch ")
                .is_some_and(|reference| reference.trim() == format!("refs/heads/{branch}"))
            {
                if let Some(path) = current.clone() {
                    return Ok(path);
                }
            }
        }
        Err(format!(
            "branch '{branch}' has no worktree checked out, so there is nowhere to run git for node '{}' — start or resume the session that owns it first",
            node.node_id
        ))
    }

    pub(crate) fn dirty_paths(&self, worktree: &Path) -> Result<Vec<String>, String> {
        let output = git(&self.git, worktree, &["status", "--porcelain"])?;
        Ok(output
            .lines()
            .filter_map(|line| {
                let path = line.get(3..)?.trim();
                if path.is_empty() {
                    None
                } else {
                    Some(
                        path.rsplit_once(" -> ")
                            .map(|(_, new)| new)
                            .unwrap_or(path)
                            .trim_matches('"')
                            .to_string(),
                    )
                }
            })
            .collect())
    }

    pub(crate) fn refuse_dirty_or_running(
        &self,
        node: &WorkItem,
        worktree: &Path,
    ) -> Result<(), String> {
        let dirty = self.dirty_paths(worktree)?;
        if !dirty.is_empty() {
            return Err(format!(
                "the worktree for node '{}' has uncommitted changes to {} — commit or stash them before rebasing",
                node.node_id,
                dirty.join(", ")
            ));
        }
        if let Some(session_id) = self.is_running(node) {
            return Err(format!(
                "session {session_id} is running: stop it before its branch is rebased"
            ));
        }
        Ok(())
    }

    /// (base branch name for GitHub, ref to rebase onto / merge against)
    pub(crate) fn effective_base(
        &self,
        stack: &WorkQueue,
        node_id: &str,
        remote: &str,
        default_branch: &str,
    ) -> (String, String) {
        if let Some(node) = stack.node(node_id) {
            for parent_id in &node.parents {
                if let Some(parent) = stack.node(parent_id) {
                    if !parent.is_skipped() {
                        if let Some(branch) = parent.branch.as_deref() {
                            return (branch.to_string(), branch.to_string());
                        }
                    }
                }
            }
        }
        (
            default_branch.to_string(),
            format!("{remote}/{default_branch}"),
        )
    }

    pub(crate) fn set_phase(&self, node_id: &str, phase: &str) -> Result<(), String> {
        self.store
            .update(&self.project_id, &self.queue_id, |stack| {
                if let Some(node) = stack.nodes.iter_mut().find(|n| n.node_id == node_id) {
                    match node.pr_status.as_mut() {
                        Some(status) => status.phase = phase.to_string(),
                        None => {
                            node.pr_status = Some(GithubPrStatus {
                                phase: phase.to_string(),
                                url: None,
                                error: None,
                            })
                        }
                    }
                }
            })
            .map(drop)
            .map_err(|e| e.to_string())
    }

    pub(crate) fn pull_number(
        &self,
        stack: &WorkQueue,
        node: &WorkItem,
        gh: &dyn WorkQueueGithub,
    ) -> Result<u64, String> {
        if let Some(branch) = node.branch.as_deref() {
            if let Some(pr) = gh
                .get_open_pr(branch)
                .map_err(|e| format!("get_open_pr failed: {e}"))?
            {
                return Ok(pr.number);
            }
        }
        tddy_work_queue_rules::pull_numbers::pull_number_for_node(stack, &node.node_id)
    }

    /// What pushes a node's worktree, or the refusal of `what` on a host given nothing that does.
    pub(crate) fn git_op_runner(
        &self,
        what: &str,
    ) -> Result<Arc<dyn tddy_worktree_service_api::api::session_git_ops::SessionGitOpRunner>, String>
    {
        self.git_ops.clone().ok_or_else(|| {
            tddy_worktree_service_rules::removal::no_worktree_operations(what)
                .message()
                .to_string()
        })
    }

    pub(crate) fn realign(
        &self,
        node: &WorkItem,
        base_branch: &str,
        base_ref: &str,
    ) -> Result<(), String> {
        let project = self.project()?;
        let repo_root = PathBuf::from(&project.main_repo_path);
        let remote = self.remote_name(&project, &repo_root);
        let branch = node
            .branch
            .as_deref()
            .ok_or_else(|| format!("node '{}' owns no branch yet", node.node_id))?;
        let worktree = self.worktree_for(node, &repo_root)?;
        self.refuse_dirty_or_running(node, &worktree)?;
        let engine = self.engine.get()?;
        // Asked for before the rebase: a branch that could not be pushed is not rewritten.
        let git_ops = self.git_op_runner(&format!("the push of {branch}"))?;
        let old_base = engine
            .merge_base(
                &(self.git)().map_err(|e| e.to_string())?,
                &worktree,
                branch,
                base_ref,
            )
            .unwrap_or_else(|_| base_ref.to_string());
        engine
            .rebase_onto(
                &(self.git)().map_err(|e| e.to_string())?,
                &*self.host_git,
                &repo_root,
                base_ref,
                &old_base,
                branch,
            )
            .map_err(|e| format!("rebase of {branch} onto {base_branch} failed: {e}"))?;
        let token =
            project_push_token(&project, &self.identity, &self.github_cli, &self.os_user).ok();
        let identity = PushIdentity {
            env: Vec::new(),
            remote_name: Some(remote.clone()),
            account_token: token,
        };
        let target = SessionTarget {
            session_id: node.session_id.clone().unwrap_or_default(),
            project_id: self.project_id.clone(),
            worktree: Some(worktree.clone()),
            branch: branch.to_string(),
            base_ref: base_ref.to_string(),
            is_active: false,
            codebase: None,
        };
        git_ops
            .run_git_op(
                &(self.git)().map_err(|e| e.to_string())?,
                &target,
                GitOp::Push {
                    force_with_lease: true,
                },
                &identity,
            )
            .map_err(|e| format!("force-push of {branch} to {remote} failed: {e}"))?;
        let gh = self.github_client()?;
        if let Some(pr) = gh
            .get_open_pr(branch)
            .map_err(|e| format!("get_open_pr failed: {e}"))?
        {
            gh.patch_pr_base(pr.number, base_branch)
                .map_err(|e| format!("patch_pr_base failed: {e}"))?;
        }
        Ok(())
    }
}

pub(super) fn node_of<'a>(stack: &'a WorkQueue, node_id: &str) -> Result<&'a WorkItem, String> {
    stack
        .node(node_id)
        .ok_or_else(|| format!("node '{node_id}' not found"))
}

/// The project's default branch — the trunk a group's brief bases its members against
/// (`#pr-groups` 5/5), and the base every git step falls back to. The same resolution
/// [`GitEnv::default_branch`] answers, over the project row read here.
/// What the blocking `work` reaches GitHub as — the tool name and vault operation the async
/// pre-gate settles — or `None` for the local-only conflict listing, which asks nobody
/// (`#vault-prompt` 5/5). Propagations and landings settle as work-queue tools, the rest as
/// work-item git tools.
pub(super) fn vault_gate_of(
    work: &GitWork,
) -> Option<(&'static str, tddy_accounts_api::api::VaultOperation)> {
    use tddy_accounts_api::api::VaultOperation;
    match work {
        GitWork::Merge { .. } => Some((
            tddy_tool_engine_session_tools::work_item_git_tools::PR_MERGE,
            VaultOperation::WorkItemGit,
        )),
        GitWork::Close { .. } => Some((
            tddy_tool_engine_session_tools::work_item_git_tools::PR_CLOSE,
            VaultOperation::WorkItemGit,
        )),
        GitWork::Repoint { .. } => Some((
            tddy_tool_engine_session_tools::work_item_git_tools::PR_REPOINT,
            VaultOperation::WorkItemGit,
        )),
        GitWork::SetParents { .. } => Some((
            tddy_tool_engine_session_tools::work_item_git_tools::PR_SET_PARENTS,
            VaultOperation::WorkItemGit,
        )),
        GitWork::Propagate { .. } => Some((
            tddy_tool_engine_session_tools::work_queue_land_tools::WORK_ITEM_PROPAGATE,
            VaultOperation::WorkQueue,
        )),
        GitWork::Land { .. } => Some((
            tddy_tool_engine_session_tools::work_queue_land_tools::WORK_QUEUE_LAND,
            VaultOperation::WorkQueue,
        )),
        GitWork::ResolveConflicts { .. } => None,
    }
}

pub(crate) fn project_default_branch(
    git: &tddy_git_exec_contract::GitResolver,
    plumbing: &dyn tddy_git_api::api::GitPlumbing,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    projects_dir: &Path,
    project: &ProjectData,
) -> String {
    let reference = git()
        .ok()
        .and_then(|git| {
            tddy_projects::project_storage::effective_integration_base_ref_for_project(
                &git,
                plumbing,
                fs.as_ref(),
                projects_dir,
                &project.project_id,
            )
            .ok()
        })
        .or_else(|| project.main_branch_ref.clone());
    match reference
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(reference) => reference
            .rsplit_once('/')
            .map(|(_, branch)| branch.to_string())
            .unwrap_or_else(|| reference.to_string()),
        None => "main".to_string(),
    }
}

pub(crate) fn run_git_work(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    env: &GitEnv,
    work: GitWork,
) -> Result<Value, String> {
    match work {
        GitWork::Merge {
            node_id,
            merge_method,
        } => node_ops::merge_node(fs, env, &node_id, merge_method),
        GitWork::Close { node_id } => node_ops::close_node(env, &node_id),
        GitWork::Repoint { node_id, new_base } => {
            node_ops::repoint_node(env, &node_id, new_base.as_deref())
        }
        GitWork::SetParents { node_id, parents } => node_ops::set_parents(env, &node_id, &parents),
        GitWork::ResolveConflicts { node_id } => node_ops::resolve_conflicts(env, &node_id),
        GitWork::Propagate { item_id, force } => land_ops::propagate_tool(env, &item_id, force),
        GitWork::Land {
            from_wave,
            to_wave,
            held_up,
            merge_method,
        } => land_ops::land_waves(fs, env, from_wave, to_wave, &held_up, merge_method),
    }
}

pub(crate) mod journal;
pub(crate) mod land_ops;
mod node_ops;
mod queue_ports;
