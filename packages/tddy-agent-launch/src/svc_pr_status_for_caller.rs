use std::path::PathBuf;

use crate::work_queue_parent;
use tddy_session_split::service_util;

use tddy_service::proto::types::BranchSession;

use tddy_service::proto::session::BranchConflict;

use tddy_service::proto::session::StartSessionRequest;

use crate::managed_launch::prepare_managed_workflow_inner;

use crate::managed_launch::ManagedLaunch;

use std::sync::Arc;

use tddy_service::proto::work_queue::LinkWorkItemRequest;

use tddy_service::proto::work_queue::ResolveWorkItemBaseRequest;

use tddy_rpc::Request;

use tddy_daemon_kernel::daemon_identity::local_instance_id_for_config;

use tddy_rpc::Status;

use std::path::Path;

use crate::launch_ports::LaunchSessions;

impl LaunchSessions {
    /// Resolve what a spawn's worktree is cut from, on the daemon that owns its `work_queue_parent`.
    ///
    /// The parent's base is read out of the parent's own `changeset.yaml` — its stack, or its
    /// branch — so only the daemon holding that session can produce it. A parent this daemon owns
    /// (no host named, or its own) is resolved straight off its disk, exactly as before. A parent
    /// another daemon owns travels as a `ResolveWorkItemBase` call, taken through this daemon's own
    /// PR-stack handler so a forwarded resolution follows precisely the path a client's would, peer
    /// routing and refusals included. That handler lives above this crate and is reached through
    /// the [`DaemonRpcFamilies`](crate::DaemonRpcFamilies) port, so a host never given it refuses
    /// with `FAILED_PRECONDITION` rather than resolve the parent off the wrong disk.
    ///
    /// An empty `base_ref` from the owner is `None`, not `Some("")`: it says the parent named no
    /// chain base for this branch, and the caller then applies the project default. A refusal is a
    /// refusal, reported with the owner's own message.
    pub(crate) async fn resolve_chain_base_ref_status(
        &self,
        lookup: &work_queue_parent::WorkItemBaseLookup<'_>,
    ) -> Result<Option<String>, Status> {
        if !lookup.selected_integration_base_ref.trim().is_empty() {
            return Ok(None);
        }
        match tddy_core::classify_stack_parent_route(
            &local_instance_id_for_config(&self.config),
            lookup.work_queue_parent,
            lookup.work_queue_parent_daemon_instance_id,
        ) {
            tddy_core::WorkQueueParentRoute::NoParent => Ok(None),
            tddy_core::WorkQueueParentRoute::Local => tddy_core::resolve_chain_base_ref_off_worker(
                lookup.sessions_base.to_path_buf(),
                lookup.work_queue_parent.map(str::to_string),
                lookup.repo_root.to_path_buf(),
                lookup.work_item_id.to_string(),
                lookup.new_branch_name.to_string(),
            )
            .await
            .map_err(Status::failed_precondition),
            tddy_core::WorkQueueParentRoute::OwnedByPeer { daemon_instance_id } => {
                let base_ref = self
                    .host
                    .work_queue()?
                    .resolve_work_item_base(Request::direct(ResolveWorkItemBaseRequest {
                        session_token: lookup.session_token.to_string(),
                        daemon_instance_id,
                        work_queue_parent: lookup
                            .work_queue_parent
                            .unwrap_or_default()
                            .trim()
                            .to_string(),
                        project_id: lookup.project_id.trim().to_string(),
                        new_branch_name: lookup.new_branch_name.trim().to_string(),
                        // Travels with the question: the owner runs the same node-keyed lookup this
                        // daemon would, so a renamed branch does not lose the node one host over
                        // either (D34).
                        work_item_id: lookup.work_item_id.trim().to_string(),
                    }))
                    .await?
                    .into_inner()
                    .base_ref;
                Ok(Some(base_ref).filter(|b| !b.is_empty()))
            }
        }
    }

    /// Record on a pr-stack orchestrator's planned node the branch a child spawn just created, plus
    /// the child session as the fallback route back to that branch.
    ///
    /// The spawn paths already write the *reverse* link (`orchestrator_session_id` in the child's
    /// changeset). Without this forward link the node owns no branch, and the stack wedges:
    /// [`tddy_core::changeset::WorkQueue::base_ref_for_spawn`] refuses every descendant ("non-merged
    /// parent … has no branch to base onto yet"), a node's duplicate-spawn guard
    /// never trips, and the orchestrator dashboard shows no child state or PR for a running child.
    ///
    /// Called once the child's branch exists (right after worktree setup) — that is precisely the
    /// condition `base_ref_for_spawn` gates descendants on. A new session claiming a branch a node
    /// already owns repoints the fallback to it (last writer wins): the branch is what the stack is
    /// built on, and sessions on it come and go (restart, re-attach) without changing that.
    ///
    /// Writes **this** daemon's sessions tree, and is therefore only correct where the orchestrator
    /// is this daemon's own session: the branch-derived lookup it performs needs the plan on disk.
    /// That is a spawn made on the orchestrator's own host that names no node, such as a
    /// conversation the orchestrator spawns. A spawn that *does* name one is routed to the owner instead
    /// ([`Self::record_spawn_on_stack_node`], D34/D35).
    pub fn link_work_item_to_spawned_branch(
        sessions_base: &std::path::Path,
        work_queue_parent: Option<&str>,
        new_branch_name: &str,
        child_session_id: &str,
    ) -> Result<(), Status> {
        let Some(sp) = work_queue_parent else {
            return Ok(());
        };
        let Some((parent_dir, _stack, node_id)) =
            tddy_core::work_item_for_spawn(sessions_base, sp, "", new_branch_name)
        else {
            return Ok(());
        };
        tddy_core::changeset::link_work_item_to_session(
            &parent_dir,
            &node_id,
            child_session_id,
            Some(new_branch_name.trim().to_string()),
        )
        .map_err(|e| {
            Status::internal(format!(
                "failed to link stack node '{node_id}' to child session {child_session_id}: {e}"
            ))
        })?;
        log::info!(
            target: "tddy_daemon::connection_service",
            "recorded branch '{}' on pr-stack node '{}' of orchestrator {} (child session {})",
            new_branch_name.trim(),
            node_id,
            sp,
            child_session_id
        );
        Ok(())
    }

    /// Record a spawn on the planned node it materializes, on the daemon that owns the
    /// orchestrator.
    ///
    /// Two paths, and which one applies is decided by whether the caller **named a node**:
    ///
    /// - A named node travels as a `LinkWorkItem` call, taken through this daemon's own PR-stack
    ///   handler — reached through the [`DaemonRpcFamilies`](crate::DaemonRpcFamilies) port — so a
    ///   forwarded link follows precisely the path a client's would, peer routing and refusals
    ///   included. This is the only path that works when the orchestrator lives one host over,
    ///   where its plan is not on this disk to be read or written at all (D35). A host never given
    ///   the port refuses with `FAILED_PRECONDITION` rather than skip the link.
    /// - No node named keeps the branch-derived local write. That is a spawn the orchestrator makes
    ///   on its own host, such as a conversation.
    ///
    /// The node is never derived from the branch on the routed path (D34): `new_branch_name` is the
    /// operator's to edit in the create dialog before confirming, so a rename would silently link
    /// nothing — or link the wrong node.
    pub(crate) async fn record_spawn_on_stack_node(
        &self,
        link: &work_queue_parent::WorkItemLink<'_>,
    ) -> Result<(), Status> {
        let node_id = link.node_id.trim();
        if node_id.is_empty() {
            return Self::link_work_item_to_spawned_branch(
                link.sessions_base,
                Some(link.orchestrator_session_id),
                link.branch,
                link.child_session_id,
            );
        }
        self.host
            .work_queue()?
            .link_work_item(Request::direct(LinkWorkItemRequest {
                session_token: link.session_token.to_string(),
                daemon_instance_id: link.orchestrator_daemon_instance_id.trim().to_string(),
                orchestrator_session_id: link.orchestrator_session_id.trim().to_string(),
                item_id: node_id.to_string(),
                child_session_id: link.child_session_id.trim().to_string(),
                branch: link.branch.trim().to_string(),
            }))
            .await?;
        Ok(())
    }

    /// Handle `StartSession` for `session_type = "claude-cli"` sessions.
    ///
    /// Requires a valid, registered project. Creates a real git worktree under the project's
    /// main repo (via `tddy_core::setup_worktree_for_session_with_optional_chain_base`), then
    /// spawns the `claude` binary in a PTY.
    ///
    /// `initial_prompt` — when non-empty, passed as a positional argument to `claude` so it
    /// receives the first user turn on startup (e.g. `claude "build feature X"`).
    /// Resolve the goal a managed session should resume at: the goal persisted in `changeset.yaml`,
    /// falling back to the recipe's start goal when no meaningful state is recorded yet (empty or the
    /// default `Init`). Managed sessions persist a valid goal id on every committed transition.
    pub(crate) fn managed_resume_goal(
        session_dir: &Path,
        recipe: &Arc<dyn tddy_core::workflow::recipe::WorkflowRecipe>,
    ) -> tddy_core::workflow::ids::GoalId {
        let persisted = tddy_core::read_changeset(session_dir)
            .ok()
            .map(|cs| cs.state.current.into_inner())
            .unwrap_or_default();
        let p = persisted.trim();
        if p.is_empty() || p == "Init" {
            recipe.start_goal()
        } else {
            tddy_core::workflow::ids::GoalId::new(p)
        }
    }

    /// Build the managed-workflow wiring for a claude-cli session and return the launch inputs: the
    /// [`ManagedWorkflow`](crate::session_toolcall::ManagedWorkflow) (its listener must be kept alive
    /// for the session's lifetime), the orchestration-prompt file path to append to claude's system
    /// prompt, and the per-session env (`TDDY_SOCKET` + a `PATH` that resolves `tddy-tools`) for the
    /// process that runs `tddy-tools transition`.
    ///
    /// `prompt_dir` is where the prompt file is written: the session dir for a non-sandboxed session,
    /// the jail-visible context dir for a sandboxed one. `resume_at` selects the controller's initial
    /// goal — `None` for a new session (recipe start goal), `Some` to resume an existing one.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare_managed_workflow(
        &self,
        session_id: &str,
        recipe: Arc<dyn tddy_core::workflow::recipe::WorkflowRecipe>,
        session_dir: &Path,
        worktree_path: &Path,
        prompt_dir: &Path,
        tddy_tools_path: &str,
        resume_at: Option<tddy_core::workflow::ids::GoalId>,
        conversation_spawn_handler: Option<Arc<dyn tddy_core::toolcall::ConversationSpawnHandler>>,
        github_credential_handler: Option<Arc<dyn tddy_core::toolcall::GithubCredentialHandler>>,
        ssh_key_handler: Option<Arc<dyn tddy_core::toolcall::ssh_key::SshKeyHandler>>,
    ) -> Result<ManagedLaunch, Status> {
        prepare_managed_workflow_inner(
            &*self.fs,
            &self.tddy_data_dir,
            session_id,
            recipe,
            session_dir,
            worktree_path,
            prompt_dir,
            tddy_tools_path,
            resume_at,
            conversation_spawn_handler,
            github_credential_handler,
            ssh_key_handler,
        )
    }

    /// The conflict a `StartSession` request must be answered with instead of creating anything, or
    /// `None` when creation may proceed.
    ///
    /// Fires only for an explicit `new_branch_from_base` with a non-empty `new_branch_name` and
    /// `on_branch_conflict = "reject"`:
    /// - a generated branch name (`claude-cli/<short-id>`, `workspace/<short-id>`) is derived from the
    ///   session uuid and cannot collide, so the empty intent is never checked;
    /// - `work_on_selected_branch` is the intent that deliberately joins an owned branch;
    /// - an empty `on_branch_conflict` keeps the suffixing behaviour every existing caller relies on.
    ///
    /// The project is resolved only once a conflict is established, so a request that may proceed
    /// keeps whatever error the session-type dispatch would have produced for its project.
    ///
    /// See docs/ft/daemon/session-branch-conflict.md.
    pub(crate) async fn owned_branch_conflict(
        &self,
        os_user: &str,
        req: &StartSessionRequest,
    ) -> Result<Option<BranchConflict>, Status> {
        if req.on_branch_conflict.trim() != "reject"
            || req.branch_worktree_intent.trim() != "new_branch_from_base"
        {
            return Ok(None);
        }
        let branch = req.new_branch_name.trim().to_string();
        if branch.is_empty() {
            return Ok(None);
        }

        let sessions_base = tddy_session_activity::user_sessions_path::sessions_base_for_user(
            os_user,
            Some(&self.tddy_data_dir),
        )
        .ok_or_else(|| Status::internal("could not resolve sessions path"))?;
        let branch_for_scan = branch.clone();
        let live = self.live_sessions().await;
        let owner = service_util::spawn_blocking_with_timeout(
            self.config.spawn_worker_request_timeout(),
            "StartSession: scan sessions by branch",
            move || {
                tddy_worktree_service::branch_owner::find_session_owning_branch(
                    &tddy_session_activity::session_reader::DaemonSessionListing::new(live),
                    &sessions_base,
                    &branch_for_scan,
                )
            },
        )
        .await?;
        let Some(owner) = owner else {
            return Ok(None);
        };

        let (_, project) = service_util::find_registered_project(
            &self.tddy_data_dir,
            os_user,
            req.project_id.trim(),
        )?;
        let repo_root = PathBuf::from(&project.main_repo_path);
        let branch_for_suggestion = branch.clone();
        let suggested_branch_name = service_util::spawn_blocking_with_timeout(
            self.config.spawn_worker_request_timeout(),
            "StartSession: first free suffixed branch name",
            move || {
                Ok(tddy_core::worktree::first_free_suffixed_branch_name(
                    &repo_root,
                    &branch_for_suggestion,
                ))
            },
        )
        .await?;

        Ok(Some(BranchConflict {
            branch,
            owner: Some(BranchSession {
                exists: true,
                session_id: owner.session_id,
                is_active: owner.is_active,
                status: owner.status,
            }),
            suggested_branch_name,
        }))
    }

    /// The refusal a start that would put an agent session in a project's primary checkout is
    /// answered with: `FAILED_PRECONDITION` naming the live session that holds it. Quiet when the
    /// start works somewhere else, or nothing holds the checkout.
    ///
    /// Two shapes put an agent in a primary checkout: the start names it as its `repo_path` (the
    /// web New-session form's Main checkout kind), and a `work_on_selected_branch` start whose
    /// branch's existing worktree **is** the primary checkout — the reuse the worktree cut makes
    /// when the branch is checked out there. Both are judged here, beside the branch conflict and
    /// before anything is created: a cut that ran first would build a session whose checkout is
    /// already held. The reuse is read with the same worktree lookup the cut makes
    /// (`worktree_path_for_branch`), so what this check refuses is exactly what the cut would
    /// have reused.
    ///
    /// A `workspace` session is never judged — the placement it adopts is its own, and a shell in
    /// the checkout is not an agent committing to it.
    pub(crate) async fn refuse_a_held_primary_checkout(
        &self,
        os_user: &str,
        req: &StartSessionRequest,
    ) -> Result<(), Status> {
        let launch = crate::harness_from_spec::requested_session_launch(
            &self.coding_agents,
            &req.session_type,
        )?;
        if !matches!(launch, crate::harness_from_spec::SessionLaunch::AgentCli(_)) {
            return Ok(());
        }

        let live = self.live_sessions().await;
        let sessions_base = tddy_session_activity::user_sessions_path::sessions_base_for_user(
            os_user,
            Some(&self.tddy_data_dir),
        )
        .ok_or_else(|| Status::internal("could not resolve sessions path"))?;
        let projects_dir = tddy_daemon_kernel::user_paths::projects_path_for_user(
            os_user,
            Some(&self.tddy_data_dir),
        )
        .ok_or_else(|| Status::internal("could not resolve projects path"))?;
        let repo_path = req.repo_path.trim().to_string();
        let intent = req.branch_worktree_intent.trim().to_string();
        let selected_branch = req.selected_branch_to_work_on.trim().to_string();
        let project_id = req.project_id.trim().to_string();
        let cuts_on_this_host = req.target.is_none() && req.ssh_config_host.trim().is_empty();
        let tddy_data_dir = self.tddy_data_dir.clone();
        let os_user = os_user.to_string();
        let fs = Arc::clone(&self.fs);
        let held_by = service_util::spawn_blocking_with_timeout(
            self.config.spawn_worker_request_timeout(),
            "StartSession: the primary checkout a start would work in, and who holds it",
            move || {
                let Some(held) = the_primary_checkout_of(
                    &*fs,
                    &tddy_data_dir,
                    &os_user,
                    &repo_path,
                    &intent,
                    &selected_branch,
                    &project_id,
                    cuts_on_this_host,
                ) else {
                    return Ok(None);
                };
                let projects = tddy_projects::project_storage::read_projects(&projects_dir)?;
                // The listing reads every recorded session; which of them is live is the claim's
                // own judgement, made over `live`.
                let listing = TheSessionsOnDisk { sessions_base };
                Ok(
                    tddy_worktree_service::primary_checkout_claim::primary_checkout_holder(
                        &*fs, &projects, &live, &listing, &held,
                    )
                    .map(|holder| (held, holder)),
                )
            },
        )
        .await?;
        if let Some((held, holder)) = held_by {
            log::info!(
                "StartSession: refusing a start on the primary checkout {}: held by session {}",
                held.display(),
                holder.session_id
            );
            return Err(tddy_worktree_service::primary_checkout_claim::refusal(
                &held, &holder,
            ));
        }
        Ok(())
    }
}

/// The project primary checkout an agent session's start would work in: the `repo_path` it names,
/// or — when the start works on a selected branch on this host — the existing worktree the cut
/// reuses, which for the branch a primary checkout is on is the checkout itself. `None` for a
/// start that works somewhere else.
#[allow(clippy::too_many_arguments)] // one value per field the request names; a struct would name them twice
fn the_primary_checkout_of(
    fs: &dyn tddy_fs::Fs,
    tddy_data_dir: &Path,
    os_user: &str,
    repo_path: &str,
    intent: &str,
    selected_branch: &str,
    project_id: &str,
    cuts_on_this_host: bool,
) -> Option<PathBuf> {
    if !repo_path.is_empty() {
        return fs.canonicalize(Path::new(repo_path)).ok();
    }
    if intent != "work_on_selected_branch"
        || selected_branch.is_empty()
        || project_id.is_empty()
        || !cuts_on_this_host
    {
        return None;
    }
    let (_, project) =
        service_util::find_registered_project(tddy_data_dir, os_user, project_id).ok()?;
    let repo_root = service_util::project_repo_root(&project).ok()?;
    let reused = tddy_core::worktree_path_for_branch(
        &repo_root,
        tddy_core::local_branch_name(selected_branch),
    )?;
    let primary = fs.canonicalize(Path::new(&project.main_repo_path)).ok()?;
    let reused = fs.canonicalize(&reused).ok()?;
    (reused == primary).then_some(reused)
}

/// The sessions this daemon serves, as the primary-checkout rule reads them.
struct TheSessionsOnDisk {
    sessions_base: PathBuf,
}

impl tddy_worktree_service::primary_checkout_claim::SessionListing for TheSessionsOnDisk {
    fn sessions(
        &self,
    ) -> anyhow::Result<Vec<tddy_worktree_service::primary_checkout_claim::SessionClaim>> {
        use tddy_worktree_service::primary_checkout_claim::SessionClaim;

        Ok(tddy_session_activity::session_reader::list_sessions_in_dir(
            &self.sessions_base,
            &tddy_daemon_kernel::live_sessions::LiveSessions::none(),
        )?
        .into_iter()
        .map(|session| SessionClaim {
            session_id: session.session_id,
            name: session.display_name,
            repo_path: (!session.repo_path.is_empty()).then(|| PathBuf::from(session.repo_path)),
            is_workspace: tddy_coding_agent_specs::is_no_agent_session_type(&session.session_type),
        })
        .collect())
    }
}
