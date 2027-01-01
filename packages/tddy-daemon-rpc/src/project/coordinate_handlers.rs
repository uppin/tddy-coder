//! Family D project RPCs at the `project.ProjectService` coordinate.

use std::collections::BTreeMap;
use std::path::PathBuf;

use uuid::Uuid;

use super::clone_destination::project_path_under_home_from_user_relative;
use super::coordinate_route::CoordinateRoute;
use super::entries::{self, merge_listed_projects_with_peers};
use super::lifecycle_listing;
use super::recreate::{checkout_of, deleted_project_at};
use super::ProjectRpcHandler;
use tddy_daemon_kernel_api::api::daemon_identity::local_instance_id_for_config;
use tddy_projects::project_storage::{self, ProjectData};
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::project::ProjectEntry as ConnProjectEntry;
use tddy_service_interface::proto::project::{
    CreateProjectRequest, CreateProjectResponse, ListProjectBranchesRequest,
    ListProjectBranchesResponse, ListProjectsRequest, ListProjectsResponse, ProjectEntry,
    SetProjectDefaultBranchRequest, SetProjectDefaultBranchResponse,
};
use tddy_session_lifecycle::connection_service::{as_user_project_git, wire_same};
use tddy_spawn::{spawn_worker, spawner};

impl ProjectRpcHandler {
    /// Clone `git_url` into `destination` as `os_user` on the daemon's spawn backend.
    ///
    /// Deliberately no deadline: a clone is as slow as its repository and network, is killable and
    /// leaves no partial destination. The unary RPC reports no progress (see
    /// `docs/dev/todo/2026-10-24-stream-create-project-and-add-to-host-clone-progress.md`).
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
                    self.fs.as_ref(),
                    &socket_path,
                    &os_user,
                    (&git_url, &destination),
                    ssh_env,
                    |_| {},
                    |_| {},
                )
                .await
                .map_err(|e| format!("{e:#}"))
            }
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker => {
                let spawn_client = self.clone_backend.worker.clone();
                let fs = std::sync::Arc::clone(&self.fs);
                let git = std::sync::Arc::clone(&self.git);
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
                        spawner::clone_as_user_with_env(
                            &git()?,
                            fs.as_ref(),
                            &os_user,
                            &git_url,
                            &destination,
                            &env,
                        )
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
        let projects_dir = self
            .user_dirs
            .projects_path_for_user(os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve projects path"))?;
        let projects = project_storage::read_projects_on(self.fs.as_ref(), &projects_dir)
            .map_err(|e| Status::internal(e.to_string()))?;
        let local_daemon_id = local_instance_id_for_config(&self.config);
        let mut entries: Vec<ConnProjectEntry> = Vec::with_capacity(projects.len());
        let host_git = crate::installed_host_git(&self.host_git)?;
        for p in projects {
            let repo_root = PathBuf::from(&p.main_repo_path);
            let default_remote = entries::resolve_default_remote_or_empty(
                &crate::resolved_git(&self.git)?,
                &self.fs,
                &host_git,
                &projects_dir,
                &p.project_id,
                &repo_root,
                os_user,
            )
            .await;
            entries.push(entries::project_entry_from(
                &p,
                local_daemon_id.clone(),
                default_remote,
            ));
        }
        log::debug!(
            target: "tddy_daemon::connection_service",
            "list_projects: local_registry_rows={} local_daemon_instance_id={}",
            entries.len(),
            local_daemon_id
        );
        // `local_only`: this daemon's rows only, so a peer's fan-out into `ListProjects` ends here.
        let conn_projects = if req.local_only {
            lifecycle_listing::local_listing(entries, req.include_deleted)
        } else {
            let merged = merge_listed_projects_with_peers(
                &*self.eligible_daemon_source,
                &req.session_token,
                entries,
            )
            .await;
            let sessions_base = self
                .user_dirs
                .sessions_base_for_user(os_user, Some(&self.tddy_data_dir))
                .ok_or_else(|| Status::internal("could not resolve sessions path"))?;
            lifecycle_listing::reconciled_listing(
                self,
                merged,
                req.include_deleted,
                &local_daemon_id,
                &projects_dir,
                &sessions_base,
                os_user,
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

        let projects_dir = self
            .user_dirs
            .projects_path_for_user(os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve projects path"))?;

        // Asked before anything is cloned or registered.
        let host_git = crate::installed_host_git(&self.host_git)?;

        // Re-creating a deleted project's repository restores it rather than adding a second row over
        // the checkout it kept: matched by git URL (needs no clone destination), then by destination.
        if let Some(deleted) = deleted_project_at(&self.fs, &projects_dir, git_url, "")? {
            return self
                .restore_instead_of_creating(&req.session_token, git_url, deleted)
                .await;
        }
        let user_rel = req.user_relative_path.trim();
        let destination = if !user_rel.is_empty() {
            project_path_under_home_from_user_relative(os_user, user_rel)
                .map_err(Status::invalid_argument)?
        } else {
            let base = self
                .user_dirs
                .repos_base_for_user(os_user, self.config.repos_base_path_or_default())
                .ok_or_else(|| Status::internal("could not resolve repos base path"))?;
            base.join(name)
        };
        if let Some(deleted) =
            deleted_project_at(&self.fs, &projects_dir, git_url, &checkout_of(&destination))?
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
            &crate::resolved_git(&self.git)?,
            &self.fs,
            &host_git,
            &projects_dir,
            &project.project_id,
            &repo_root,
            os_user,
        )
        .await;
        let entry = entries::project_entry_from(
            &project,
            local_instance_id_for_config(&self.config),
            default_remote,
        );
        project_storage::add_project_on(self.fs.as_ref(), &projects_dir, project)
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
                    let inner =
                    tddy_daemon_kernel_api::api::peer_calls::forward_set_project_default_branch(
                        room,
                        &peer_instance_id,
                        &wire_same(&req)?,
                    )
                    .await?;
                    return Ok(Response::new(wire_same(&inner)?));
                }
            };

        let projects_dir = self
            .user_dirs
            .projects_path_for_user(os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve projects path"))?;

        // Validate ref shape and project first: invalid_argument / not_found before any mutation.
        tddy_git_api::api::validate_chain_pr_integration_base_ref(req.main_branch_ref.trim())
            .map_err(|e| Status::invalid_argument(format!("invalid main_branch_ref: {e}")))?;
        if project_storage::find_project_on(self.fs.as_ref(), &projects_dir, project_id)
            .map_err(|e| Status::internal(e.to_string()))?
            .is_none()
        {
            return Err(Status::not_found("project not found"));
        }

        let host_git = crate::installed_host_git(&self.host_git)?;
        project_storage::set_project_default_branch(
            self.fs.as_ref(),
            &projects_dir,
            project_id,
            req.main_branch_ref.trim(),
        )
        .map_err(|e| Status::internal(e.to_string()))?;

        let stored = project_storage::find_project_on(self.fs.as_ref(), &projects_dir, project_id)
            .map_err(|e| Status::internal(e.to_string()))?
            .ok_or_else(|| Status::internal("project vanished after write"))?;
        log::info!(
            "SetProjectDefaultBranch: project_id={} main_branch_ref={}",
            project_id,
            stored.main_branch_ref.as_deref().unwrap_or_default()
        );
        let repo_root = PathBuf::from(&stored.main_repo_path);
        let default_remote = entries::resolve_default_remote_or_empty(
            &crate::resolved_git(&self.git)?,
            &self.fs,
            &host_git,
            &projects_dir,
            &stored.project_id,
            &repo_root,
            os_user,
        )
        .await;
        Ok(Response::new(SetProjectDefaultBranchResponse {
            project: Some(wire_same(&entries::project_entry_from(
                &stored,
                local_id,
                default_remote,
            ))?),
        }))
    }

    /// Replace which account a project uses at each provider, here or on a peer with the same id.
    ///
    /// Same routing as [`Self::set_project_default_branch_at_project_coordinate`]: the assignment is
    /// a property of the logical project, so every host holding a row for it has to learn about it.
    pub(crate) async fn set_project_accounts_at_project_coordinate(
        &self,
        request: Request<tddy_service_interface::proto::project::SetProjectAccountsRequest>,
    ) -> Result<Response<tddy_service_interface::proto::project::SetProjectAccountsResponse>, Status>
    {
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
                let inner = tddy_daemon_kernel_api::api::peer_calls::forward_set_project_accounts(
                    room,
                    &peer_instance_id,
                    &wire_same(&req)?,
                )
                .await?;
                return Ok(Response::new(wire_same(&inner)?));
            }
        };

        let projects_dir = self
            .user_dirs
            .projects_path_for_user(os_user, Some(&self.tddy_data_dir))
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
        if project_storage::find_project_on(self.fs.as_ref(), &projects_dir, project_id)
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
        let host_git = crate::installed_host_git(&self.host_git)?;
        project_storage::set_project_accounts(
            self.fs.as_ref(),
            &projects_dir,
            project_id,
            &accounts,
            req.local_gh,
        )
        .map_err(|e| {
            if e.is::<project_storage::LocalGhWithGithubAccount>() {
                Status::invalid_argument(e.to_string())
            } else {
                Status::internal(e.to_string())
            }
        })?;

        let stored = project_storage::find_project_on(self.fs.as_ref(), &projects_dir, project_id)
            .map_err(|e| Status::internal(e.to_string()))?
            .ok_or_else(|| Status::internal("project vanished after write"))?;
        log::info!(
            "SetProjectAccounts: project_id={} accounts={}",
            project_id,
            stored.accounts.len()
        );
        let repo_root = PathBuf::from(&stored.main_repo_path);
        let default_remote = entries::resolve_default_remote_or_empty(
            &crate::resolved_git(&self.git)?,
            &self.fs,
            &host_git,
            &projects_dir,
            &stored.project_id,
            &repo_root,
            os_user,
        )
        .await;
        Ok(Response::new(
            tddy_service_interface::proto::project::SetProjectAccountsResponse {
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

        let projects_dir = self
            .user_dirs
            .projects_path_for_user(os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve projects path"))?;
        let project = project_storage::find_project_on(self.fs.as_ref(), &projects_dir, project_id)
            .map_err(|e| Status::internal(e.to_string()))?
            .ok_or_else(|| Status::not_found("project not found"))?;
        let timeout = self.config.spawn_worker_request_timeout();
        let (branches, remote) = as_user_project_git::list_project_branches_as_user(
            &crate::resolved_git(&self.git)?,
            &self.fs,
            os_user,
            timeout,
            as_user_project_git::ProjectBranchesQuery {
                projects: &tddy_projects::project_storage::FileProjectStore::new(self.fs.clone()),
                projects_dir: &projects_dir,
                project: &project,
                limit: BRANCH_LIST_LIMIT,
                host_git: &crate::installed_host_git(&self.host_git)?,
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
