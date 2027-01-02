use crate::exec_tool::project_home::daemon_home::registered_project;
use crate::exec_tool::project_home::daemon_home::DaemonProjectHome;
use crate::exec_tool::project_home::status_error;
use crate::exec_tool::project_home_session_follow;
use crate::exec_tool::project_home_start_options::{describe_start_options, StartOptionsSources};
use async_trait::async_trait;
use std::path::PathBuf;
use std::sync::Arc;
use tddy_agent_launch::back_channel::native_peer_name_of;
use tddy_changeset_format::session_lifecycle::unified_session_dir_path;
use tddy_rpc::Request;
use tddy_service_interface::proto::session::{ListSessionsRequest, Signal};
use tddy_tool_engine::delivery_route::{delivery_route_for, DeliveryInputs};
use tddy_tool_engine::project_home_tools::{
    ListProjectSessionsResult, ListedSession, ProjectHomePort,
};
use tddy_tool_engine::project_home_worktree_tools::WorktreeEntry;
use tddy_tool_engine::session_follow::{SessionActivity, ToolCallBodies, TranscriptItem};
use tddy_tool_engine::start_options::{StartOptions, StartOptionsQuery};
use tddy_tool_engine_api::api::start_ledger::{StartHandle, StartLedgerRecord};
use tddy_tool_engine_api::api::start_session_args::{StartContext, StartSessionArgs};
use tddy_worktree_service_api::api::worktree_files::WorktreeFiles;
use tddy_worktree_service_rules::removal::no_worktree_operations;
use tddy_worktree_service_rules::session_git_ops::PushIdentity;
use tddy_worktree_service_rules::session_target::{CodebaseHalf, SessionTarget, TargetRecord};

#[async_trait]
impl ProjectHomePort for DaemonProjectHome {
    /// The host's choices for a start, answered from this host's own RPCs and sessions. A remote
    /// host's answer is the one it gives for itself: the tool forwards a call that names it.
    async fn start_options(
        &self,
        project_id: &str,
        query: StartOptionsQuery,
    ) -> anyhow::Result<StartOptions> {
        describe_start_options(
            StartOptionsSources {
                session_token: &self.session_token,
                daemon_instance_id: &self.daemon_instance_id,
                launch: &self.launch,
                catalog: &self.catalog,
                projects: &self.projects,
                host_service: self.host_service.as_ref(),
                provider_accounts: self.provider_accounts.as_deref(),
            },
            project_id,
            query,
        )
        .await
    }

    async fn list_sessions(
        &self,
        project_id: &str,
        home_session_id: &str,
    ) -> anyhow::Result<Vec<ListedSession>> {
        let listed = self
            .launch
            .list_sessions_at_session_coordinate(Request::direct(ListSessionsRequest {
                session_token: self.session_token.clone(),
                include_peers: false,
                include_starts: false,
            }))
            .await
            .map_err(|status| anyhow::anyhow!(status.message().to_string()))?
            .into_inner();
        let agents = self.launch.coding_agents.agents();
        let orchestrator_is_native_peer = listed
            .sessions
            .iter()
            .find(|s| s.session_id == home_session_id)
            .and_then(|home| agents.for_session_type(&home.session_type))
            .is_some_and(|agent| agent.peer_name().is_some());
        let host_label = self
            .launch
            .peer_routing
            .host_label(&self.daemon_instance_id);
        Ok(listed
            .sessions
            .into_iter()
            .filter(|s| s.project_id == project_id && s.session_id != home_session_id)
            .map(|s| ListedSession {
                delivery_route: Some(delivery_route_for(&DeliveryInputs {
                    peer_name: &native_peer_name_of(&s.session_id),
                    agent: agents.for_session_type(&s.session_type),
                    on_target: s.target.is_some() || !s.ssh_config_host.is_empty(),
                    orchestrator_is_native_peer,
                })),
                display_name: Some(s.display_name).filter(|name| !name.is_empty()),
                agent_status: if s.activity_status.is_empty() {
                    s.status
                } else {
                    s.activity_status
                },
                session_id: s.session_id,
                branch: s.branch,
                worktree: s.repo_path,
                is_active: s.is_active,
                pending_elicitation: s.pending_elicitation,
                daemon_instance_id: self.daemon_instance_id.clone(),
                host_label: host_label.clone(),
            })
            .collect())
    }

    async fn list_peer_sessions(
        &self,
        _project_id: &str,
        _home_session_id: &str,
    ) -> ListProjectSessionsResult {
        match &self.peers {
            Some(peers) => peers.list().await,
            None => ListProjectSessionsResult {
                sessions: Vec::new(),
                unreachable_hosts: Vec::new(),
            },
        }
    }

    /// The start is begun on this daemon's streamed start path, which forwards it to the host the
    /// arguments name, and recorded in the start ledger of `home_session_id`, the orchestrator the
    /// session is linked to. Answers with the handle once the start has named its task.
    async fn start_session(
        &self,
        project_id: &str,
        home_session_id: &str,
        args: StartSessionArgs,
    ) -> anyhow::Result<StartHandle> {
        let target_id = args.target.clone();
        let resolved = if target_id.is_empty() {
            None
        } else {
            Some(
                self.host_service
                    .resolve_derived_host(&self.session_token, &target_id)
                    .await
                    .map_err(|e| anyhow::anyhow!(e.to_string()))?,
            )
        };
        let mut request = args.into_request(StartContext {
            session_token: self.session_token.clone(),
            project_id: project_id.to_string(),
            orchestrator_session_id: home_session_id.to_string(),
            // The **durable** id: the started session's back channel to its orchestrator must
            // survive the orchestrator's daemon restarting, which mints the routing id again.
            orchestrator_daemon_instance_id: self.durable_instance_id.clone(),
        });
        if let Some(resolved) = resolved {
            request.daemon_instance_id = resolved.parent_instance_id;
            request.target = Some(resolved.target);
        }
        let ledger = self.start_ledger_of(home_session_id)?;
        self.launch
            .begin_recorded_start(request, &self.os_user, ledger)
            .await
    }

    async fn get_session_start(
        &self,
        home_session_id: &str,
        start_id: &str,
    ) -> anyhow::Result<StartLedgerRecord> {
        self.start_ledger_of(home_session_id)?.read(start_id)
    }

    /// Stop the start on the host its task runs on: this host's task registry, or the peer's
    /// `CancelTask`. The record reads cancelled once the start's stream has ended.
    async fn cancel_session_start(
        &self,
        home_session_id: &str,
        start_id: &str,
    ) -> anyhow::Result<()> {
        let ledger = self.start_ledger_of(home_session_id)?;
        self.launch
            .cancel_recorded_start(ledger.as_ref(), start_id, &self.session_token)
            .await
    }

    async fn push_identity(&self, target: &SessionTarget) -> anyhow::Result<PushIdentity> {
        let identity = self.identity.clone();
        let github_cli = self.github_cli.clone();
        let os_user = self.os_user.clone();
        let sessions_base = self.sessions_base.clone();
        let projects_dir = self
            .user_dirs
            .projects_path_for_user(&self.os_user, Some(&self.tddy_data_dir));
        let session_id = target.session_id.clone();
        let project_id = target.project_id.clone();
        let fs = std::sync::Arc::clone(&self.fs);
        let (env, remote_name, account_token) = tokio::task::spawn_blocking(move || {
            let project = match registered_project(&fs, projects_dir.as_deref(), &project_id) {
                Ok(project) => Some(project),
                Err(reason) => {
                    log::warn!(
                        "project-home git: target session {session_id} has no git identity: its project could not be read: {reason}"
                    );
                    None
                }
            };
            let session_dir = unified_session_dir_path(&sessions_base, &session_id);
            let env = identity
                .session_identity_in(&*fs, &session_id, &os_user, &session_dir, project.as_ref())
                .git_environment;
            let remote_name = project
                .as_ref()
                .and_then(|project| project.remote_name.clone());
            let account_token = project.as_ref().and_then(|project| {
                let token = if project.local_gh {
                    tddy_agent_launch::session_acting_identity::local_gh_github_token(
                        &github_cli,
                        &os_user,
                        &project.git_url,
                    )
                } else {
                    identity
                        .acting_identity(&project.accounts)
                        .map(|acting| acting.token)
                        .map_err(|refusal| refusal.to_string())
                };
                match token {
                    Ok(token) => Some(token),
                    Err(reason) => {
                        log::warn!(
                            "project-home git: target session {session_id} has no push token: {reason}"
                        );
                        None
                    }
                }
            });
            (env, remote_name, account_token)
        })
        .await
        .map_err(|e| anyhow::anyhow!("reading the target's git identity failed: {e}"))?;
        Ok(PushIdentity {
            env,
            remote_name,
            account_token,
        })
    }

    fn git_program(&self) -> anyhow::Result<tddy_git_exec_contract::GitProgram> {
        Ok((self.launch.git)()?)
    }

    fn worktree_files(&self) -> anyhow::Result<Arc<dyn WorktreeFiles>> {
        match &self.launch.worktrees {
            Some(worktrees) => Ok(Arc::clone(worktrees) as Arc<dyn WorktreeFiles>),
            None => Err(anyhow::anyhow!(
                no_worktree_operations("the read of the session's worktree").message
            )),
        }
    }

    async fn run_git_op(
        &self,
        target: SessionTarget,
        op: tddy_worktree_service_rules::session_git_ops::GitOp,
        identity: PushIdentity,
    ) -> Result<
        tddy_worktree_service_rules::session_git_ops::GitOpOutcome,
        tddy_worktree_service_rules::session_git_ops::GitOpError,
    > {
        let Some(runner) = self.launch.session_git_op_runner.clone() else {
            return Err(
                tddy_worktree_service_rules::session_git_ops::GitOpError::Git(
                    no_worktree_operations("the git operation on the session's worktree")
                        .message()
                        .to_string(),
                ),
            );
        };
        let resolver = Arc::clone(&self.launch.git);
        tokio::task::spawn_blocking(move || {
            let git = resolver().map_err(|e| {
                tddy_worktree_service_rules::session_git_ops::GitOpError::Git(e.to_string())
            })?;
            runner.run_git_op(&git, &target, op, &identity)
        })
        .await
        .map_err(|e| {
            tddy_worktree_service_rules::session_git_ops::GitOpError::Git(format!(
                "git task failed: {e}"
            ))
        })?
    }

    /// The worktrees of `project_id` on this host, from the snapshot the Worktrees screen's stream
    /// opens with, so the tool and the screen cannot disagree (`#start-parity` 3/9).
    async fn list_worktrees(&self, project_id: &str) -> anyhow::Result<Vec<WorktreeEntry>> {
        let worktrees = self
            .host_worktrees("ListWorktrees")
            .map_err(anyhow::Error::msg)?;
        let main_repo = worktrees
            .project_main_repo_on_host(
                &tddy_projects::project_storage::FileProjectStore::new(self.fs.clone()),
                self.user_dirs.as_ref(),
                &self.tddy_data_dir,
                &self.os_user,
                &self.daemon_instance_id,
                project_id,
            )
            .map_err(|status| anyhow::anyhow!(status.message().to_string()))?;
        let calculator = self.worktree_sizes("ListWorktrees")?;
        let project_id = project_id.to_string();
        let git = (self.launch.git)()?;
        let rows = tokio::task::spawn_blocking(move || {
            calculator.project_worktree_snapshot(&git, &main_repo, &project_id)
        })
        .await
        .map_err(|e| anyhow::anyhow!("reading the worktrees failed: {e}"))?;
        Ok(rows.into_iter().map(WorktreeEntry::from).collect())
    }

    async fn session_activity(&self, target: &SessionTarget) -> anyhow::Result<SessionActivity> {
        project_home_session_follow::session_activity(&self.fs, &self.sessions_base, target).await
    }

    async fn session_transcript(
        &self,
        target: &SessionTarget,
    ) -> anyhow::Result<Vec<TranscriptItem>> {
        project_home_session_follow::session_transcript(&self.fs, &self.sessions_base, target).await
    }

    async fn session_tool_call(
        &self,
        target: &SessionTarget,
        tool_call_id: &str,
    ) -> anyhow::Result<Option<ToolCallBodies>> {
        project_home_session_follow::session_tool_call(
            &self.fs,
            &self.sessions_base,
            target,
            tool_call_id,
        )
        .await
    }

    /// Stop `target`'s agent as a `terminate_session` task — SIGTERM, the stop grace, then
    /// SIGKILL — answering once it is gone (`#hard-stop` 1/5, `#start-parity` 7/9). The record,
    /// worktree and branch are left as they are.
    async fn terminate_session(
        &self,
        target: &SessionTarget,
    ) -> anyhow::Result<tddy_tool_engine::project_home_terminate::TerminationAnswer> {
        let session_dir = unified_session_dir_path(&self.sessions_base, &target.session_id);
        let report = self
            .launch
            .terminate_session_dir(
                &self.os_user,
                &session_dir,
                &target.session_id,
                Signal::Sigterm as i32,
                &self.session_token,
                tddy_agent_launch::terminate_task::StopCause::Terminate,
            )
            .await
            .map_err(status_error)?;
        Ok(
            tddy_tool_engine::project_home_terminate::TerminationAnswer {
                task_id: report.task_id,
                outcome: report.outcome,
                capture_path: report
                    .capture_path
                    .map(|path| path.display().to_string())
                    .unwrap_or_default(),
            },
        )
    }

    /// Enqueue the Worktrees screen's size walk: one worktree (membership-checked on git's own
    /// worktree list, as `CalculateWorktreeSize` checks it), or every worktree of the project
    /// (`#start-parity` 8/9). Answers once the walks are queued; the calculator reports the rest.
    async fn refresh_worktree_disk_usage(
        &self,
        project_id: &str,
        path: Option<&str>,
    ) -> anyhow::Result<tddy_tool_engine::project_home_disk_refresh::RefreshQueued> {
        let worktrees = self
            .host_worktrees("RefreshWorktreeDiskUsage")
            .map_err(anyhow::Error::msg)?;
        let main_repo = worktrees
            .project_main_repo_on_host(
                &tddy_projects::project_storage::FileProjectStore::new(self.fs.clone()),
                self.user_dirs.as_ref(),
                &self.tddy_data_dir,
                &self.os_user,
                &self.daemon_instance_id,
                project_id,
            )
            .map_err(|status| anyhow::anyhow!(status.message().to_string()))?;
        let calculator = self.worktree_sizes("RefreshWorktreeDiskUsage")?;
        let wanted = path.map(PathBuf::from);
        let git = Arc::clone(&self.launch.git);
        let targets = tokio::task::spawn_blocking(move || -> anyhow::Result<Vec<PathBuf>> {
            match wanted {
                None => Ok(worktrees
                    .list_worktree_diff_rows(&git()?, &main_repo)
                    .into_iter()
                    .map(|row| row.path)
                    .collect()),
                Some(path) if worktrees.worktree_path_is_listed(&git()?, &main_repo, &path) => {
                    Ok(vec![path])
                }
                Some(path) => anyhow::bail!(
                    "worktree path {} is not in git worktree list",
                    path.display()
                ),
            }
        })
        .await
        .map_err(|e| anyhow::anyhow!("reading the worktrees failed: {e}"))??;
        for target in &targets {
            calculator.enqueue(project_id, target).await;
        }
        Ok(tddy_tool_engine::project_home_disk_refresh::RefreshQueued {
            queued: targets.len(),
        })
    }

    async fn session_role_of(&self, session_id: &str) -> anyhow::Result<Option<String>> {
        Ok(self
            .rows()
            .await?
            .into_iter()
            .find(|row| row.entry.session_id == session_id)
            .map(|row| row.entry.session_role)
            .filter(|role| !role.is_empty()))
    }

    async fn target_records(&self) -> anyhow::Result<Vec<TargetRecord>> {
        Ok(self
            .rows()
            .await?
            .into_iter()
            .map(|row| TargetRecord {
                worktree: Some(row.entry.repo_path)
                    .filter(|p| !p.is_empty())
                    .map(PathBuf::from),
                session_id: row.entry.session_id,
                project_id: row.entry.project_id,
                branch: row.branch,
                base_ref: row.base_ref,
                is_active: row.entry.is_active,
                codebase: match (
                    row.entry.codebase_daemon_instance_id.trim(),
                    row.entry.codebase_session_id.trim(),
                ) {
                    (daemon, session) if !daemon.is_empty() && !session.is_empty() => {
                        Some(CodebaseHalf {
                            daemon_instance_id: daemon.to_string(),
                            session_id: session.to_string(),
                        })
                    }
                    _ => None,
                },
            })
            .collect())
    }
}
