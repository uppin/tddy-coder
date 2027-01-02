//! Bodies of the `WorkQueueHandler` methods that `ports.rs` delegates here, as inherent methods
//! of [`WorkQueueRpcHandler`].
//!
//! TODO: these are a verbatim hand move out of the trait impl in `ports.rs` — the restructure
//! engine cannot cut a trait impl (no extract-into-function after a `forward_if_addressed` guard).

use super::guards::{token_for_repoint, validate_repoint_target};
use super::pr_status::owner_repo_from_repo_root;
use super::project_stacks::{require_a_stack, work_queue_target};
use super::WorkQueueRpcHandler;
use crate::exec_tool::work_queue_tools::attached_github;
use std::sync::Arc;
use tddy_projects::project_storage;
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::work_queue::{RepointWorkItemRequest, RepointWorkItemResponse};
use tddy_session_lifecycle::connection_service::{local_gh_github_token, project_github_token};

impl WorkQueueRpcHandler {
    pub(super) async fn repoint_work_item_rpc(
        &self,
        request: Request<RepointWorkItemRequest>,
    ) -> Result<Response<RepointWorkItemResponse>, Status> {
        let req = request.into_inner();
        let (github_user, os_user_owned) = self.authenticated_user(&req.session_token)?;
        let target = work_queue_target(req.stack.as_ref(), &req.session_id)?;
        if let Some(answered) = self
            .forward_if_addressed::<_, RepointWorkItemResponse>("RepointWorkItem", &target, &req)
            .await?
        {
            return Ok(Response::new(answered));
        }
        let _ = &github_user;
        let os_user = &os_user_owned;
        if req.item_id.trim().is_empty() {
            return Err(Status::invalid_argument("node_id is required"));
        }
        let sessions_base = self
            .user_dirs
            .sessions_base_for_user(os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve sessions path"))?;
        let session_dir = self.session_dir_for_target(&sessions_base, &target)?;
        require_a_stack(&self.fs, &session_dir)?;

        // A repoint rebases a local branch and re-targets a PR base, so it needs the real checkout:
        // an unknown one is a precondition failure, not a repoint attempted in the session directory.
        let repo_root = tddy_changeset_api::api::session_metadata::repo_root_for_session(
            self.fs.as_ref(),
            &session_dir,
        )
        .ok_or_else(|| {
            Status::failed_precondition(
                "no checkout is recorded for this session, so its repository could not be resolved",
            )
        })?;
        let owner_repo = owner_repo_from_repo_root(&self.git, &repo_root).unwrap_or_default();
        let git = crate::resolved_git(&self.git)?;
        let host_git = crate::installed_host_git(&self.host_git)?;
        let default_branch = host_git
            .resolve_default_integration_base_ref(&git, &repo_root)
            .map_err(|e| {
                Status::failed_precondition(format!("could not resolve default branch: {e}"))
            })?;

        let node_id = req.item_id.trim().to_string();

        // On the wire, an unnamed target means "the project's default branch" — the daemon's own
        // resolved ref, substituted here.
        //
        // A client cannot always name it: `ProjectEntry.main_branch_ref` is empty for a project that
        // stores no default, and the web then renders "Repoint to default branch". Forwarding that
        // empty string would instead select the recipe's drop-merged-parents rule, which in the very
        // case this feature exists for — a predecessor whose PR merged but whose plan still records
        // `open` — drops nothing at all and returns success against an unchanged plan. The operator
        // would see no error and no change.
        //
        // The recipe's `None` mode is therefore in-process only; it is never reachable from here.
        let requested_target = if req.target_base_branch.trim().is_empty() {
            default_branch.as_str()
        } else {
            req.target_base_branch.as_str()
        };

        // The named target must be a branch this node can be based onto: the repoint retains only
        // the parents that own it, so an unvalidated target is a silent plan rewrite.
        let stack = tddy_changeset_api::api::store::read_session_stack(
            std::sync::Arc::clone(&self.fs),
            &session_dir,
        )
        .map_err(|e| Status::internal(e.to_string()))?
        .unwrap_or_default();
        let parent_branches: Vec<String> = stack
            .node(&node_id)
            .map(|node| {
                node.parents
                    .iter()
                    .filter_map(|parent_id| stack.node(parent_id)?.branch.clone())
                    .collect()
            })
            .unwrap_or_default();
        let target_base_branch = validate_repoint_target(
            requested_target,
            &default_branch,
            &parent_branches
                .iter()
                .map(String::as_str)
                .collect::<Vec<&str>>(),
        )
        .map_err(Status::invalid_argument)?;

        // Only a node that owns a branch has a PR to re-target, so only it needs GitHub. Its token is
        // the account the orchestrator's project is assigned, from the caller's own vault — resolved
        // here, before the plan is rewritten, so a refusal changes nothing. The login-keyed
        // `retained_github_token` is not used: it is the credential this stack retires.
        let node_owns_branch = stack
            .node(&node_id)
            .is_some_and(|node| node.branch.is_some());
        let token = token_for_repoint(node_owns_branch, || {
            let project_id = tddy_changeset_api::api::session_metadata::read_session_metadata_on(
                self.fs.as_ref(),
                &session_dir,
            )
            .map_err(|e| format!("the orchestrator's session metadata could not be read: {e}"))?
            .project_id;
            let projects_dir = self
                .user_dirs
                .projects_path_for_user(os_user, Some(&self.tddy_data_dir))
                .ok_or_else(|| "could not resolve the projects path".to_string())?;
            let project = project_storage::find_project_on(
                self.fs.as_ref(),
                &projects_dir,
                project_id.trim(),
            )
            .map_err(|e| format!("the orchestrator's project could not be read: {e}"))?
            .ok_or_else(|| {
                format!("the orchestrator's project '{project_id}' is not registered")
            })?;
            // The session's own source (its sidecar), else this host's row of its project.
            let local_gh =
                match tddy_changeset_api::api::session_github_source::read_session_github_source_on(
                    self.fs.as_ref(),
                    &session_dir,
                )
                .map_err(|e| format!("the orchestrator's GitHub source could not be read: {e}"))?
                {
                    Some(source) => {
                        source
                            == tddy_changeset_api::api::session_github_source::SessionGithubSource::LocalGh
                    }
                    None => project.local_gh,
                };
            if local_gh {
                return local_gh_github_token(&self.github_cli, os_user, &project.git_url);
            }
            project_github_token(
                &self.fs,
                self.credential_vaults.clone(),
                Arc::clone(&self.user_resolver),
                &req.session_token,
                &project.accounts,
            )
        })?;

        // Taken before the plan is rewritten too: a host with no GitHub refuses, changing nothing.
        let clients = attached_github(&self.work_queue_github.get().cloned())
            .map_err(Status::failed_precondition)?
            .clone();

        let engine = self
            .work_queue_engine
            .get()
            .map_err(Status::failed_precondition)?;

        let session_dir_for_op = session_dir.clone();
        let fs = std::sync::Arc::clone(&self.fs);
        let resolver = std::sync::Arc::clone(&self.git);
        tokio::task::spawn_blocking(move || {
            // A plan-only repoint reaches no GitHub call, so it holds no credential.
            let gh = match token {
                Some(token) => clients.client_for(&owner_repo, &token),
                None => clients.client_without_credential(&owner_repo),
            };
            engine.repoint_work_item(
                &resolver().map_err(|e| e.to_string())?,
                &*host_git,
                &tddy_work_queue_api::api::items::SessionWorkQueue {
                    fs,
                    session_dir: &session_dir_for_op,
                },
                &repo_root,
                &tddy_work_queue_api::api::items::RepointRequest {
                    node_id: &node_id,
                    default_branch: &default_branch,
                    target_base_branch: target_base_branch.as_deref(),
                },
                &*gh,
            )
        })
        .await
        .map_err(|e| Status::internal(format!("repoint_work_item join error: {e}")))?
        .map_err(Status::failed_precondition)?;

        // Re-read the just-updated changeset and reuse the same serializer as `ListSessions`
        // enrichment so the response's `work_queue_json` is the exact wire shape `PrStackScreen`
        // already knows how to parse.
        let work_queue_json = self.session_records.work_queue_json(&session_dir);
        Ok(Response::new(RepointWorkItemResponse { work_queue_json }))
    }
}
