//! The PR-stack git tools ([`tddy_tool_engine_session_tools::work_item_git_tools`]) answered on this daemon
//! (`#orchestrators` 10/11).
//!
//! Routed from `run_locally` beside the plan tools ([`super::work_queue_tools`]) and classified the same
//! way (`work_queue_caller_of`): only the owner of the addressed queue is served, and a call naming another
//! host with `daemon_instance_id` is forwarded whole to that host, one hop.
//!
//! Every git step runs **here, in the node's own worktree** — the worktree of the project's
//! repository that holds the node's branch — never in the caller's checkout:
//!
//! - a rebase (`work_item_repoint`, `work_item_set_parents`) is refused, untouched, while that worktree has
//!   uncommitted changes or the node's session is running, then force-pushes with lease to the
//!   project's remote with the project account's token
//!   ([`tddy_worktree_service_rules::session_git_ops::PushIdentity`]);
//! - `work_item_resolve_conflicts` finds the conflicting paths with `git merge-tree --write-tree`,
//!   leaving the worktree exactly as it was, and with `delegate` hands them to the node's session
//!   through `SendSessionMessage` (running) or `ResumeSession` with the message (stopped) —
//!   `#orchestrators` 4/11's turn port;
//! - `work_item_spawn_session` starts the node's session through the daemon's start path, its stack parent
//!   the caller, and binds the node to the started session;
//! - `work_item_merge` / `work_item_close` reach GitHub as the project's account.
//!
//! A merge keeps its crash-safety journal beside the queue, in its owning session's directory
//! (`<sessions>/<queue_id>/work-queue.op.json`).
//!
//! Feature doc: docs/ft/coder/pr-stacking.md § Merge and repoint.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;
use tddy_changeset_format::work_queue_store::WorkQueueStore;
use tddy_host_service_api::api::github_cli::HostGithubCli;
use tddy_rpc::Status;
use tddy_service_interface::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_session_lifecycle::connection_service::session_acting_identity::SessionAccountAccess;
use tddy_tool_engine_contract::ToolOutcome;
use tddy_tool_engine_session_tools::work_item_git_tools::{
    execute_stack_git_tool, WorkItemGitOp, WorkItemGitToolPort,
};
use tddy_tool_engine_session_tools::work_queue_access::WorkQueueAccess;
use tddy_tool_engine_session_tools::work_queue_tools::{
    addressed_stack_id, WorkQueueCaller, WorkQueueToolPort,
};

use super::project_home::caller::record_call;
use super::work_queue_tools::{work_queue_caller_of, AttachedGithub};
use super::ExecToolRpcHandler;
use crate::exec_tool::project_home::daemon_home::DaemonProjectHome;
use crate::exec_tool::work_queue_tools::stack_tools::DaemonStackTools;

impl ExecToolRpcHandler {
    /// Serve `req`'s stack git tool: read the caller's records (the owner of its own queue and
    /// nothing else is served — checked against the addressed queue by the tool), forward a call
    /// naming another host, else run it on this host's queue and record the call.
    pub(super) async fn run_stack_git_tool(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &Path,
    ) -> Result<ExecuteToolResponse, Status> {
        if let Some(answered) = self
            .forwarded_to_the_queues_host(req, sessions_base)
            .await?
        {
            return Ok(answered);
        }
        let tool = &req.tool_name;
        let (caller, access) = work_queue_caller_of(&self.fs, sessions_base, &req.session_id)?
            .ok_or_else(|| {
                Status::permission_denied(format!(
                    "tool {tool} is served only to a session that owns a work queue"
                ))
            })?;
        if !tddy_tool_engine_session_tools::work_item_git_tools::is_stack_git_tool_offered_to(
            access, tool,
        ) {
            return Err(Status::permission_denied(format!(
                "tool {tool} is not offered to a session that only a work queue addresses: the git \
                 tools are served to a queue's owner alone"
            )));
        }
        let response = match self.served_on_target_host(req).await? {
            Some(answered) => answered,
            None => {
                let os_user = self.os_user_of(&req.session_token)?;
                let port = self.work_item_git_tool_port(req, os_user, sessions_base)?;
                response_of(execute_stack_git_tool(&port, &caller, tool, &req.args_json).await)
            }
        };
        record_call(&self.fs, sessions_base, req, &response);
        Ok(response)
    }

    /// Serve a stack git tool called by a session another host holds — forwarded here by that
    /// host — once the daemon that owns the session has confirmed the session exists.
    /// Such a caller owns no stack here, so a call must name the stack it acts on.
    pub(super) async fn serve_stack_git_tool_for_caller_held_elsewhere(
        &self,
        req: &ExecuteToolRequest,
        caller: WorkQueueCaller,
        os_user: String,
        sessions_base: &Path,
    ) -> ExecuteToolResponse {
        match self.work_item_git_tool_port(req, os_user, sessions_base) {
            Ok(port) => response_of(
                execute_stack_git_tool(&port, &caller, &req.tool_name, &req.args_json).await,
            ),
            Err(status) => ExecuteToolResponse {
                result_json: String::new(),
                is_error: true,
                error_message: status.message().to_string(),
                job_id: String::new(),
                job_running: false,
            },
        }
    }

    /// Serve `req`'s group-session tool (`#pr-groups` 5/5): `work_group_spawn_session`, the queue
    /// owner's alone, and `work_group_member_worktree`, the session the group records alone — the
    /// latter's access rule is the leg's own serve-time check, never queue access. A call naming
    /// another host's queue is forwarded whole, like the stack tools'. Served ahead of the stack
    /// tools: the spawn parses as a stack tool but runs through the start port, not the blocking
    /// group dispatcher. Any other tool is `Ok(None)` — `run_locally` moves on.
    pub(super) async fn run_group_session_tool(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &Path,
    ) -> Result<Option<ExecuteToolResponse>, Status> {
        if !tddy_tool_engine_session_tools::work_group_session_tools::is_work_group_session_tool(
            &req.tool_name,
        ) && req.tool_name
            != tddy_tool_engine_session_tools::work_group_tools::WORK_GROUP_SPAWN_SESSION
        {
            return Ok(None);
        }
        if let Some(answered) = self
            .forwarded_to_the_queues_host(req, sessions_base)
            .await?
        {
            return Ok(Some(answered));
        }
        let (caller, _) = work_queue_caller_of(&self.fs, sessions_base, &req.session_id)?
            .ok_or_else(|| {
                Status::permission_denied(format!(
                    "tool {} is served only to a session a work queue owns or addresses",
                    req.tool_name
                ))
            })?;
        let response = match self.served_on_target_host(req).await? {
            Some(answered) => answered,
            None => {
                let os_user = self.os_user_of(&req.session_token)?;
                self.serve_group_session_tool(req, &caller, os_user, sessions_base)
                    .await
            }
        };
        record_call(&self.fs, sessions_base, req, &response);
        Ok(Some(response))
    }

    /// Serve a group-session tool called by a session another host holds — forwarded here by that
    /// host, which confirmed the caller at its owner.
    pub(super) async fn serve_group_session_tool_for_caller_held_elsewhere(
        &self,
        req: &ExecuteToolRequest,
        caller: WorkQueueCaller,
        os_user: String,
        sessions_base: &Path,
    ) -> ExecuteToolResponse {
        self.serve_group_session_tool(req, &caller, os_user, sessions_base)
            .await
    }

    /// Serve `req`'s group-session tool for `caller`: the arguments, the spawn's owner admission,
    /// then the leg on this host's port.
    async fn serve_group_session_tool(
        &self,
        req: &ExecuteToolRequest,
        caller: &WorkQueueCaller,
        os_user: String,
        sessions_base: &Path,
    ) -> ExecuteToolResponse {
        let tool = &req.tool_name;
        let args = match group_legs::group_session_tool_args_of(tool, &req.args_json) {
            Ok(args) => args,
            Err(status) => return refused_response(status),
        };
        if *tool == tddy_tool_engine_session_tools::work_group_tools::WORK_GROUP_SPAWN_SESSION {
            if let Err(status) =
                admit_the_queues_owner(&self.fs, sessions_base, caller, tool, &args)
            {
                return refused_response(status);
            }
        }
        match self.work_item_git_tool_port(req, os_user, sessions_base) {
            Ok(port) => response_of_answer(
                group_legs::execute_group_session_tool(&port, caller, tool, &args).await,
            ),
            Err(status) => refused_response(status),
        }
    }

    /// [`DaemonStackGitTools`] over this host for `req`'s caller.
    fn work_item_git_tool_port(
        &self,
        req: &ExecuteToolRequest,
        os_user: String,
        sessions_base: &Path,
    ) -> Result<DaemonStackGitTools, Status> {
        let stacks = self.work_queue_tool_port(req, os_user.clone(), sessions_base);
        let local_id = tddy_daemon_kernel_api::api::daemon_identity::local_instance_id_for_config(
            &self.config,
        );
        let home = self.project_home_port(req, os_user.clone(), sessions_base, None, local_id)?;
        let store = WorkQueueStore::with_fs(sessions_base, std::sync::Arc::clone(&self.fs));
        Ok(DaemonStackGitTools {
            fs: std::sync::Arc::clone(&self.fs),
            stacks,
            group_session_start: self
                .group_session_start_cell()
                .get()
                .cloned()
                .unwrap_or_else(|| {
                    Arc::new(group_legs::HomeGroupSessionStarts { home: home.clone() })
                }),
            worktree_free_space: match self.worktree_free_space_cell().get() {
                Some(attached) => Ok(Arc::clone(attached)),
                None => home
                    .host_worktrees("the measurement of the free disk space")
                    .map(|worktrees| {
                        Arc::new(group_legs::HostWorktreeFreeSpace { worktrees })
                            as Arc<dyn group_legs::WorktreeFreeSpace>
                    }),
            },
            home,
            store: store.clone(),
            sessions_base: sessions_base.to_path_buf(),
            projects_dir: store.projects_dir().to_path_buf(),
            os_user,
            identity: SessionAccountAccess::new(
                &self.fs,
                self.project_home_host.credential_vaults.clone(),
                self.user_resolver.clone(),
                &req.session_token,
            )
            .with_host_user_probe(self.project_home_host.account_identity_probe.clone())
            .with_github_cli(crate::forked_gh(&self.fs)),
            github_cli: self.project_home_host.github_cli.clone(),
            github: self.project_home_host.work_queue_github.get().cloned(),
            notification_bus: self.project_home_host.notification_bus.clone(),
            git_key_gate: self.project_home_host.git_key_gate.clone(),
            github_user: (self.user_resolver)(&req.session_token)
                .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?,
            configured_ssh: self
                .config
                .git
                .as_ref()
                .and_then(|git| git.ssh_command.clone()),
            settle: self.session_vault_settle.clone(),
        })
    }
}

/// The answer a tool's outcome is on the wire.
fn response_of(outcome: ToolOutcome) -> ExecuteToolResponse {
    ExecuteToolResponse {
        result_json: outcome.result_json,
        is_error: outcome.is_error,
        error_message: outcome.error_message,
        job_id: outcome.job_id,
        job_running: outcome.job_running,
    }
}

/// The answer a tool's JSON-or-refusal is on the wire.
fn response_of_answer(answer: Result<Value, String>) -> ExecuteToolResponse {
    match answer {
        Ok(answer) => ExecuteToolResponse {
            result_json: answer.to_string(),
            is_error: false,
            error_message: String::new(),
            job_id: String::new(),
            job_running: false,
        },
        Err(why) => error_response(why),
    }
}

/// The refusal a daemon decision is on the wire.
fn refused_response(status: Status) -> ExecuteToolResponse {
    error_response(status.message().to_string())
}

fn error_response(message: String) -> ExecuteToolResponse {
    ExecuteToolResponse {
        result_json: String::new(),
        is_error: true,
        error_message: message,
        job_id: String::new(),
        job_running: false,
    }
}

/// `work_group_spawn_session` is the queue owner's alone — the queue it names, checked explicitly
/// rather than through queue access: the member-worktree tool must never be offered by queue
/// access, so this family's admission is its own, per tool.
fn admit_the_queues_owner(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: &Path,
    caller: &WorkQueueCaller,
    tool: &str,
    args: &group_legs::GroupSessionToolArgs,
) -> Result<(), Status> {
    let queue_id = addressed_stack_id(caller, tool, args.queue_id.as_deref())
        .map_err(|why| Status::permission_denied(format!("tool {tool} is refused: {why}")))?
        .ok_or_else(|| Status::permission_denied(format!("tool {tool} names no work queue")))?;
    let access =
        tddy_tool_engine_session_tools::work_queue_tools::caller_records::access_to_queue_here(
            fs,
            sessions_base,
            caller,
            &queue_id,
        )
        .map_err(|why| Status::permission_denied(format!("tool {tool} is refused: {why}")))?;
    if access != WorkQueueAccess::Owner {
        return Err(Status::permission_denied(format!(
            "tool {tool} is served only to the session that owns work queue {queue_id}"
        )));
    }
    Ok(())
}

mod item_git_legs;

/// [`WorkItemGitToolPort`] over this host's stacks and the nodes' worktrees, for one caller: the plan
/// tools' port for the store and GitHub, and the project-home port for the node's session (its
/// target, its turn, its resume, a start).
pub(super) struct DaemonStackGitTools {
    /// The filesystem port every session-directory, changeset and project read of this
    /// handler runs through, shared with the daemon that serves it.
    pub(super) fs: Arc<dyn tddy_fs_contract::Fs>,
    pub(super) stacks: DaemonStackTools,
    pub(super) home: DaemonProjectHome,
    store: WorkQueueStore,
    sessions_base: PathBuf,
    projects_dir: PathBuf,
    os_user: String,
    identity: SessionAccountAccess,
    github_cli: Arc<dyn HostGithubCli>,
    github: AttachedGithub,
    /// Where a change of a work item is published for its queue's owner (`#workqueue` 8/14, 14/14).
    notification_bus: Option<crate::work_queue::activity::SessionPublisher>,
    /// How the group session spawn starts the session (`#pr-groups` 5/5): this host's start path,
    /// or the suite's recording double.
    group_session_start: Arc<dyn group_legs::GroupSessionStarts>,
    /// How the member-worktree leg reads the free space where the worktrees live: this host's
    /// `df`, or the suite's fixed reading; on a host given neither, the refusal saying so.
    worktree_free_space: Result<Arc<dyn group_legs::WorktreeFreeSpace>, String>,
    /// Settles the queue fetch's SSH key before git runs (`#key-unlock` 5/7); `None` fetches as
    /// before.
    git_key_gate: Option<Arc<dyn tddy_worktree_service_api::api::git_key_gate::GitKeyGate>>,
    /// The GitHub user whose call the fetch's key is settled for.
    github_user: String,
    /// The daemon's configured `git.ssh_command`, which the settled fetch's batch-mode ssh keeps.
    configured_ssh: Option<String>,
    /// What a locked vault is settled with before the tool reaches GitHub (`#vault-prompt` 5/5);
    /// `None` reads the vault as it stands, as before.
    settle: Option<tddy_agent_launch::session_vault_settle::SessionVaultSettle>,
}

#[async_trait]
impl WorkItemGitToolPort for DaemonStackGitTools {
    async fn access_to(
        &self,
        caller: &WorkQueueCaller,
        queue_id: &str,
    ) -> Result<tddy_tool_engine_session_tools::work_queue_access::WorkQueueAccess, String> {
        self.stacks.access_to(caller, queue_id).await
    }

    async fn run_stack_git_op(
        &self,
        caller: &WorkQueueCaller,
        queue_id: &str,
        op: WorkItemGitOp,
    ) -> Result<Value, String> {
        match op {
            WorkItemGitOp::SpawnChild {
                node_id,
                session_type,
                model,
            } => {
                self.spawn_child(caller, queue_id, &node_id, session_type, model)
                    .await
            }
            WorkItemGitOp::ResolveConflicts { node_id, delegate } => {
                let answer = self
                    .run_blocking(
                        caller,
                        queue_id,
                        git_work::GitWork::ResolveConflicts {
                            node_id: node_id.clone(),
                        },
                    )
                    .await?;
                if delegate {
                    if let Some(conflicts) = answer["conflicts"]
                        .as_array()
                        .filter(|paths| !paths.is_empty())
                    {
                        let paths: Vec<String> = conflicts
                            .iter()
                            .filter_map(|path| path.as_str().map(str::to_string))
                            .collect();
                        self.delegate_conflicts(caller, queue_id, &node_id, &paths)
                            .await?;
                    }
                }
                Ok(answer)
            }
            WorkItemGitOp::Merge {
                node_id,
                merge_method,
            } => {
                self.run_blocking(
                    caller,
                    queue_id,
                    git_work::GitWork::Merge {
                        node_id,
                        merge_method,
                    },
                )
                .await
            }
            WorkItemGitOp::Close { node_id } => {
                self.run_blocking(caller, queue_id, git_work::GitWork::Close { node_id })
                    .await
            }
            WorkItemGitOp::Repoint { node_id, new_base } => {
                self.run_blocking(
                    caller,
                    queue_id,
                    git_work::GitWork::Repoint { node_id, new_base },
                )
                .await
            }
            WorkItemGitOp::Propagate { item_id, force } => {
                self.run_blocking(
                    caller,
                    queue_id,
                    git_work::GitWork::Propagate { item_id, force },
                )
                .await
            }
            WorkItemGitOp::Land {
                from_wave,
                to_wave,
                merge_method,
            } => {
                let held_up = self
                    .stacks
                    .merge_holdups(&caller.project_id, queue_id)
                    .await?;
                self.run_blocking(
                    caller,
                    queue_id,
                    git_work::GitWork::Land {
                        from_wave,
                        to_wave,
                        held_up,
                        merge_method,
                    },
                )
                .await
            }
            WorkItemGitOp::SetParents { node_id, parents } => {
                let before = self.store.read(&caller.project_id, queue_id).ok();
                let answer = self
                    .run_blocking(
                        caller,
                        queue_id,
                        git_work::GitWork::SetParents {
                            node_id: node_id.clone(),
                            parents,
                        },
                    )
                    .await?;
                self.announce_parents_changed(caller, queue_id, &node_id, before)
                    .await;
                Ok(answer)
            }
        }
    }
}

pub(crate) mod git_work;
pub mod group_legs;
