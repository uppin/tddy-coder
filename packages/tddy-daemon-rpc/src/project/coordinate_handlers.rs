//! Family D project RPCs at the `project.ProjectService` coordinate.

use std::collections::BTreeMap;
use std::path::PathBuf;

use tddy_git::batch_mode_ssh_command;

use uuid::Uuid;

use super::clone_destination::project_path_under_home_from_user_relative;
use super::coordinate_route::CoordinateRoute;
use super::entries::{self, merge_listed_projects_with_peers};
use super::lifecycle_listing;
use super::recreate::{checkout_of, deleted_project_at};
use super::ProjectRpcHandler;
use tddy_daemon_kernel::daemon_identity::local_instance_id_for_config;
use tddy_daemon_kernel::user_paths::{
    projects_path_for_user, repos_base_for_user, sessions_base_for_user,
};
use tddy_projects::project_storage::{self, ProjectData};
use tddy_rpc::{Request, Response, Status};
use tddy_service::proto::project::ProjectEntry as ConnProjectEntry;
use tddy_service::proto::project::{
    CreateProjectRequest, CreateProjectResponse, ListProjectBranchesRequest,
    ListProjectBranchesResponse, ListProjectsRequest, ListProjectsResponse, ProjectEntry,
    SetProjectDefaultBranchRequest, SetProjectDefaultBranchResponse,
};
use tddy_session_lifecycle::connection_service::{spawn_blocking_with_timeout, wire_same};
use tddy_spawn::{spawn_worker, spawner};

impl ProjectRpcHandler {
    /// Settles the SSH key the clone of `git_url` needs before the clone runs, asking the caller
    /// with the at-start wait (`#key-unlock` 5/7), and answers the environment the settled clone
    /// runs with: `GIT_SSH_COMMAND` in batch mode — the configured `git.ssh_command`'s options
    /// kept — and no terminal prompt. Empty for a remote not reached over SSH, and on a host with
    /// no gate installed: the clone runs as it always has.
    pub(super) async fn settle_the_clone_key(
        &self,
        github_user: &str,
        os_user: &str,
        git_url: &str,
    ) -> Result<BTreeMap<String, String>, Status> {
        let Some(destination) = tddy_ssh_key::SshDestination::of_git_url(git_url) else {
            return Ok(BTreeMap::new());
        };
        let Some(gate) = self.git_key_gate.as_ref() else {
            return Ok(BTreeMap::new());
        };
        gate.settle(
            os_user,
            &destination,
            tddy_worktree_service::git_key_gate::KeyAsking::Caller {
                operator: github_user.to_string(),
                session_id: None,
                operation: tddy_ssh_key::KeyOperation::AddProject,
                wait: tddy_ssh_key::PromptWait::AtStart,
            },
        )
        .await
        .map_err(Status::failed_precondition)?;
        let mut env = BTreeMap::new();
        env.insert(
            "GIT_SSH_COMMAND".to_string(),
            batch_mode_ssh_command(
                self.config
                    .git
                    .as_ref()
                    .and_then(|git| git.ssh_command.as_deref()),
            ),
        );
        env.insert("GIT_TERMINAL_PROMPT".to_string(), "0".to_string());
        Ok(env)
    }

    /// Clone `git_url` into `destination` as `os_user` on the daemon's spawn backend.
    ///
    /// There is deliberately no deadline: a clone is as slow as its repository and network, and the
    /// clone itself is killable and leaves no partial destination. The RPC is unary, so it reports
    /// no progress (see `docs/dev/todo/2026-10-24-stream-create-project-and-add-to-host-clone-progress.md`).
    pub(super) async fn clone_without_deadline(
        &self,
        op_label: &'static str,
        os_user: &str,
        git_url: &str,
        destination: &std::path::Path,
        ssh_env: BTreeMap<String, String>,
    ) -> Result<(), Status> {
        let os_user = os_user.to_string();
        let git_url = git_url.to_string();
        let destination = destination.to_path_buf();
        let cloned = match self.clone_backend.choice.clone() {
            tddy_spawn::supervisor_client::SpawnBackendChoice::Supervisor { socket_path } => {
                tddy_spawn::supervisor_spawn::clone_repo_via_supervisor_with_progress(
                    &socket_path,
                    &os_user,
                    &git_url,
                    &destination,
                    ssh_env,
                    |_| {},
                    |_| {},
                )
                .await
                .map_err(|e| format!("{e:#}"))
            }
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker => {
                let spawn_client = self.clone_backend.worker.clone();
                tokio::task::spawn_blocking(move || match spawn_client {
                    Some(client) => client.clone_repo(spawn_worker::CloneRequest {
                        os_user,
                        git_url,
                        destination: destination.display().to_string(),
                        env: ssh_env,
                    }),
                    None => {
                        let env: Vec<(&str, &str)> = ssh_env
                            .iter()
                            .map(|(key, value)| (key.as_str(), value.as_str()))
                            .collect();
                        spawner::clone_as_user_with_env(&os_user, &git_url, &destination, &env)
                    }
                })
                .await
                .map_err(|e| e.to_string())
                .and_then(|cloned| cloned.map_err(|e| e.to_string()))
            }
        };
        cloned.map_err(|message| {
            log::error!("{op_label}: clone failed: {message}");
            Status::internal(message)
        })
    }

    pub(crate) async fn list_projects_at_project_coordinate(
        &self,
        request: Request<ListProjectsRequest>,
    ) -> Result<Response<ListProjectsResponse>, Status> {
        let req = request.into_inner();
        let github_user = (self.user_resolver)(&req.session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
        let os_user = &self
            .config
            .os_user_for_github(&github_user)
            .ok_or_else(|| Status::permission_denied("user not mapped to OS user"))?;
        let projects_dir = projects_path_for_user(os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve projects path"))?;
        let projects = project_storage::read_projects(&projects_dir)
            .map_err(|e| Status::internal(e.to_string()))?;
        let local_daemon_id = local_instance_id_for_config(&self.config);
        let entries: Vec<ConnProjectEntry> = projects
            .into_iter()
            .map(|p| {
                let repo_root = PathBuf::from(&p.main_repo_path);
                let default_remote = entries::resolve_default_remote_or_empty(
                    &projects_dir,
                    &p.project_id,
                    &repo_root,
                );
                entries::project_entry_from(&p, local_daemon_id.clone(), default_remote)
            })
            .collect();
        log::debug!(
            target: "tddy_daemon::connection_service",
            "list_projects: local_registry_rows={} local_daemon_instance_id={}",
            entries.len(),
            local_daemon_id
        );
        // `local_only` returns just this daemon's rows and skips peer fan-out, breaking the
        // recursion when a peer aggregation call fans out back into `ListProjects`.
        let conn_projects = if req.local_only {
            lifecycle_listing::local_listing(entries, req.include_deleted)
        } else {
            let merged = merge_listed_projects_with_peers(
                &*self.eligible_daemon_source,
                &req.session_token,
                entries,
            )
            .await;
            let sessions_base = sessions_base_for_user(os_user, Some(&self.tddy_data_dir))
                .ok_or_else(|| Status::internal("could not resolve sessions path"))?;
            lifecycle_listing::reconciled_listing(
                &self.terminals,
                merged,
                req.include_deleted,
                &local_daemon_id,
                &projects_dir,
                &sessions_base,
            )
            .await
        };
        let projects = conn_projects
            .iter()
            .map(wire_same)
            .collect::<Result<Vec<ProjectEntry>, Status>>()?;
        Ok(Response::new(ListProjectsResponse { projects }))
    }

    pub(crate) async fn create_project_at_project_coordinate(
        &self,
        request: Request<CreateProjectRequest>,
    ) -> Result<Response<CreateProjectResponse>, Status> {
        let req = request.into_inner();
        let github_user = (self.user_resolver)(&req.session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
        let os_user = &self
            .config
            .os_user_for_github(&github_user)
            .ok_or_else(|| Status::permission_denied("user not mapped to OS user"))?;

        let name = req.name.trim();
        if name.is_empty() {
            return Err(Status::invalid_argument("project name is required"));
        }
        if name.contains('/') || name.contains("..") {
            return Err(Status::invalid_argument("invalid project name"));
        }
        let git_url = req.git_url.trim();
        if git_url.is_empty() {
            return Err(Status::invalid_argument("git_url is required"));
        }

        let projects_dir = projects_path_for_user(os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve projects path"))?;

        // Creating a deleted project's repository again restores that project rather than adding a
        // second row over the checkout it kept: matched by its git URL first, which needs no clone
        // destination, then by the destination it would be cloned to.
        if let Some(deleted) = deleted_project_at(&projects_dir, git_url, "")? {
            return self
                .restore_instead_of_creating(&req.session_token, git_url, deleted)
                .await;
        }
        let user_rel = req.user_relative_path.trim();
        let destination = if !user_rel.is_empty() {
            project_path_under_home_from_user_relative(os_user, user_rel)
                .map_err(Status::invalid_argument)?
        } else {
            let base = repos_base_for_user(os_user, self.config.repos_base_path_or_default())
                .ok_or_else(|| Status::internal("could not resolve repos base path"))?;
            base.join(name)
        };
        if let Some(deleted) =
            deleted_project_at(&projects_dir, git_url, &checkout_of(&destination))?
        {
            return self
                .restore_instead_of_creating(&req.session_token, git_url, deleted)
                .await;
        }
        let ssh_env = self
            .settle_the_clone_key(&github_user, os_user, git_url)
            .await?;
        self.clone_without_deadline("create_project", os_user, git_url, &destination, ssh_env)
            .await?;

        let main_repo_path = destination
            .canonicalize()
            .unwrap_or(destination)
            .display()
            .to_string();

        let project = ProjectData {
            project_id: Uuid::new_v4().to_string(),
            name: name.to_string(),
            git_url: git_url.to_string(),
            main_repo_path,
            main_branch_ref: None,
            remote_name: None,
            host_repo_paths: std::collections::HashMap::new(),
            accounts: Vec::new(),
            local_gh: false,
            home_session_id: None,
            orchestrator_defaults: None,
            lifecycle: Default::default(),
        };
        let repo_root = PathBuf::from(&project.main_repo_path);
        let default_remote = entries::resolve_default_remote_or_empty(
            &projects_dir,
            &project.project_id,
            &repo_root,
        );
        let entry = entries::project_entry_from(
            &project,
            local_instance_id_for_config(&self.config),
            default_remote,
        );
        project_storage::add_project(&projects_dir, project)
            .map_err(|e| Status::internal(e.to_string()))?;

        Ok(Response::new(CreateProjectResponse {
            project: Some(wire_same(&entry)?),
        }))
    }

    pub(crate) async fn set_project_default_branch_at_project_coordinate(
        &self,
        request: Request<SetProjectDefaultBranchRequest>,
    ) -> Result<Response<SetProjectDefaultBranchResponse>, Status> {
        let req = request.into_inner();
        let github_user = (self.user_resolver)(&req.session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
        let os_user = &self
            .config
            .os_user_for_github(&github_user)
            .ok_or_else(|| Status::permission_denied("user not mapped to OS user"))?;

        let project_id = req.project_id.trim();
        if project_id.is_empty() {
            return Err(Status::invalid_argument("project_id is required"));
        }

        // Route to the requested host: local (empty / matching id) or forward to a peer daemon.
        let local_id =
            match self.coordinate_route("SetProjectDefaultBranch", &req.daemon_instance_id)? {
                CoordinateRoute::Local { local_id } => local_id,
                CoordinateRoute::Forward {
                    room,
                    peer_instance_id,
                } => {
                    let inner = tddy_daemon_kernel::peer_calls::forward_set_project_default_branch(
                        room,
                        &peer_instance_id,
                        &wire_same(&req)?,
                    )
                    .await?;
                    return Ok(Response::new(wire_same(&inner)?));
                }
            };

        let projects_dir = projects_path_for_user(os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve projects path"))?;

        // Validate the ref shape and project existence up front so the client gets precise codes
        // (invalid_argument / not_found) before any registry mutation.
        tddy_core::validate_chain_pr_integration_base_ref(req.main_branch_ref.trim())
            .map_err(|e| Status::invalid_argument(format!("invalid main_branch_ref: {e}")))?;
        if project_storage::find_project(&projects_dir, project_id)
            .map_err(|e| Status::internal(e.to_string()))?
            .is_none()
        {
            return Err(Status::not_found("project not found"));
        }

        project_storage::set_project_default_branch(
            &projects_dir,
            project_id,
            req.main_branch_ref.trim(),
        )
        .map_err(|e| Status::internal(e.to_string()))?;

        let stored = project_storage::find_project(&projects_dir, project_id)
            .map_err(|e| Status::internal(e.to_string()))?
            .ok_or_else(|| Status::internal("project vanished after write"))?;
        log::info!(
            "SetProjectDefaultBranch: project_id={} main_branch_ref={}",
            project_id,
            stored.main_branch_ref.as_deref().unwrap_or_default()
        );
        let repo_root = PathBuf::from(&stored.main_repo_path);
        let default_remote =
            entries::resolve_default_remote_or_empty(&projects_dir, &stored.project_id, &repo_root);
        Ok(Response::new(SetProjectDefaultBranchResponse {
            project: Some(wire_same(&entries::project_entry_from(
                &stored,
                local_id,
                default_remote,
            ))?),
        }))
    }

    /// Replace which account a project uses at each provider, on this host or a peer owning the
    /// same `project_id`.
    ///
    /// Same routing as [`Self::set_project_default_branch_at_project_coordinate`]: the assignment is
    /// a property of the logical project, so every host holding a row for it has to learn about it.
    pub(crate) async fn set_project_accounts_at_project_coordinate(
        &self,
        request: Request<tddy_service::proto::project::SetProjectAccountsRequest>,
    ) -> Result<Response<tddy_service::proto::project::SetProjectAccountsResponse>, Status> {
        let req = request.into_inner();
        let github_user = (self.user_resolver)(&req.session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
        let os_user = &self
            .config
            .os_user_for_github(&github_user)
            .ok_or_else(|| Status::permission_denied("user not mapped to OS user"))?;

        let project_id = req.project_id.trim();
        if project_id.is_empty() {
            return Err(Status::invalid_argument("project_id is required"));
        }

        // Route to the requested host: local (empty / matching id) or forward to a peer daemon.
        let local_id = match self.coordinate_route("SetProjectAccounts", &req.daemon_instance_id)? {
            CoordinateRoute::Local { local_id } => local_id,
            CoordinateRoute::Forward {
                room,
                peer_instance_id,
            } => {
                let inner = tddy_daemon_kernel::peer_calls::forward_set_project_accounts(
                    room,
                    &peer_instance_id,
                    &wire_same(&req)?,
                )
                .await?;
                return Ok(Response::new(wire_same(&inner)?));
            }
        };

        let projects_dir = projects_path_for_user(os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve projects path"))?;

        // Refuse a repeated provider before touching the registry, naming the provider.
        let mut seen = std::collections::HashSet::new();
        if let Some(dup) = req
            .accounts
            .iter()
            .find(|a| !seen.insert(a.provider.as_str()))
        {
            return Err(Status::invalid_argument(format!(
                "more than one account assigned for provider {}; a project uses one account per provider",
                dup.provider
            )));
        }
        if project_storage::find_project(&projects_dir, project_id)
            .map_err(|e| Status::internal(e.to_string()))?
            .is_none()
        {
            return Err(Status::not_found("project not found"));
        }

        let accounts: Vec<project_storage::AccountAssignment> = req
            .accounts
            .iter()
            .map(|a| project_storage::AccountAssignment {
                provider: a.provider.clone(),
                account_id: a.account_id.clone(),
            })
            .collect();
        project_storage::set_project_accounts(&projects_dir, project_id, &accounts, req.local_gh)
            .map_err(|e| {
            if e.is::<project_storage::LocalGhWithGithubAccount>() {
                Status::invalid_argument(e.to_string())
            } else {
                Status::internal(e.to_string())
            }
        })?;

        let stored = project_storage::find_project(&projects_dir, project_id)
            .map_err(|e| Status::internal(e.to_string()))?
            .ok_or_else(|| Status::internal("project vanished after write"))?;
        log::info!(
            "SetProjectAccounts: project_id={} accounts={}",
            project_id,
            stored.accounts.len()
        );
        let repo_root = PathBuf::from(&stored.main_repo_path);
        let default_remote =
            entries::resolve_default_remote_or_empty(&projects_dir, &stored.project_id, &repo_root);
        Ok(Response::new(
            tddy_service::proto::project::SetProjectAccountsResponse {
                project: Some(wire_same(&entries::project_entry_from(
                    &stored,
                    local_id,
                    default_remote,
                ))?),
            },
        ))
    }

    pub(crate) async fn list_project_branches_at_project_coordinate(
        &self,
        request: Request<ListProjectBranchesRequest>,
    ) -> Result<Response<ListProjectBranchesResponse>, Status> {
        const BRANCH_LIST_LIMIT: usize = 50;

        let req = request.into_inner();
        let github_user = (self.user_resolver)(&req.session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
        let os_user = &self
            .config
            .os_user_for_github(&github_user)
            .ok_or_else(|| Status::permission_denied("user not mapped to OS user"))?;

        let project_id = req.project_id.trim();
        if project_id.is_empty() {
            return Err(Status::invalid_argument("project_id is required"));
        }

        let projects_dir = projects_path_for_user(os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve projects path"))?;
        let project = project_storage::find_project(&projects_dir, project_id)
            .map_err(|e| Status::internal(e.to_string()))?
            .ok_or_else(|| Status::not_found("project not found"))?;
        let repo_root = PathBuf::from(&project.main_repo_path);
        if !repo_root.exists() {
            return Err(Status::invalid_argument(
                "project main repo path does not exist",
            ));
        }

        let timeout = self.config.spawn_worker_request_timeout();
        let remote = project_storage::effective_remote_name_for_project(
            &projects_dir,
            project_id,
            &repo_root,
        )
        .map_err(|e| Status::internal(e.to_string()))?;
        let remote_for_closure = remote.clone();
        let branches = spawn_blocking_with_timeout(
            timeout,
            "ListProjectBranches: git remote refs",
            move || {
                tddy_core::list_recent_remote_branches(
                    &repo_root,
                    &remote_for_closure,
                    BRANCH_LIST_LIMIT,
                )
                .map_err(|e| anyhow::anyhow!("list_recent_remote_branches failed: {}", e))
            },
        )
        .await?;

        log::debug!(
            target: "tddy_daemon::connection_service",
            "list_project_branches: project_id={} returned {} branches",
            project_id,
            branches.len()
        );

        Ok(Response::new(ListProjectBranchesResponse {
            branches,
            default_remote: remote,
        }))
    }
}
