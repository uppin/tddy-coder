use tddy_daemon_kernel::trim_to_option;
use tddy_git_exec_contract::GitProgram;

use std::path::Path;
use std::sync::OnceLock;

use tddy_core::BranchWorktreeIntent;

use tddy_rpc::Status;

use std::time::Duration;

/// The process-global spawn backend installed once by `tddy-daemon` at startup, so cross-user
/// supervised worktree and repo-existence checks route through `OsUserShell`.
static SPAWN_BACKEND: OnceLock<tddy_spawn::supervisor_client::SpawnBackendChoice> = OnceLock::new();

/// Install the daemon's spawn backend for supervised as-user worktree operations. First call wins.
pub fn set_spawn_backend(backend: tddy_spawn::supervisor_client::SpawnBackendChoice) {
    let _ = SPAWN_BACKEND.set(backend);
}

/// The installed supervised spawn backend, if one was set and supervises this host.
pub fn supervised_spawn_backend(
) -> Option<&'static tddy_spawn::supervisor_client::SpawnBackendChoice> {
    SPAWN_BACKEND.get().filter(|backend| {
        matches!(
            backend,
            tddy_spawn::supervisor_client::SpawnBackendChoice::Supervisor { .. }
        )
    })
}

/// Build a session's semantic index over its worktree into its session dir, blocking until the
/// index is terminal.
///
/// A missing embedder or a failed index is an error — no unindexed fallback — so a start that asked
/// for the index fails rather than coming up without it. The index's env pair, when a caller needs
/// one, is `tddy_semantic_index::semantic_index::semantic_index_env(session_dir)`.
pub async fn index_session_worktree(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    tddy_data_dir: &Path,
    task_registry: &tddy_task::TaskRegistry,
    session_id: &str,
    worktree_path: &Path,
    session_dir: &Path,
) -> Result<(), Status> {
    let embedder = tddy_semantic_index::production_embedder(&**fs, tddy_data_dir).map_err(|e| {
        Status::failed_precondition(format!(
            "semantic index requested but no embedder is available: {e}"
        ))
    })?;
    tddy_semantic_index::semantic_index::run_semantic_index_blocking(
        fs.clone(),
        worktree_path,
        session_dir,
        embedder,
        task_registry,
        session_id,
    )
    .await
    .map_err(|e| Status::internal(format!("semantic index failed: {e}")))?;
    Ok(())
}

/// A project registered for `os_user`, and the projects directory it was found in. A soft-deleted
/// project is refused (`failed_precondition`): everything resolved through here is new work.
pub fn find_registered_project(
    fs: &dyn tddy_fs_contract::Fs,
    tddy_data_dir: &Path,
    os_user: &str,
    project_id: &str,
) -> Result<
    (
        std::path::PathBuf,
        tddy_projects::project_storage::ProjectData,
    ),
    Status,
> {
    let projects_dir =
        tddy_daemon_kernel::user_paths::projects_path_for_user(os_user, Some(tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve projects path"))?;
    let project = tddy_projects::project_storage::find_project_on(fs, &projects_dir, project_id)
        .map_err(|e| Status::internal(e.to_string()))?
        .ok_or_else(|| Status::not_found("project not found"))?;
    tddy_projects::project_storage::refuse_if_deleted(&project)?;
    Ok((projects_dir, project))
}

/// A registered project's main checkout, which must exist on this host.
pub fn project_repo_root(
    project: &tddy_projects::project_storage::ProjectData,
) -> Result<std::path::PathBuf, Status> {
    let repo_root = std::path::PathBuf::from(&project.main_repo_path);
    if !repo_root.exists() {
        return Err(Status::invalid_argument(
            "project main repo path does not exist",
        ));
    }
    Ok(repo_root)
}

/// Whether `os_user` differs from this process's own user (so supervised work must
/// be brokered rather than run in-process).
fn is_cross_user(os_user: &str) -> bool {
    match tddy_daemon_kernel::privilege_drop::resolve_target_account(os_user) {
        Ok(account) => !account.is_this_process(),
        Err(_) => true,
    }
}

/// The supervised shell for `os_user` when this host is supervised and `os_user` is
/// another user than the daemon's; `None` keeps the caller on its in-process path.
pub fn supervised_shell_for_user(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    os_user: &str,
) -> Option<tddy_spawn::os_user_shell::OsUserShell> {
    let backend = supervised_spawn_backend()?.clone();
    if !is_cross_user(os_user) {
        return None;
    }
    let mut shell = tddy_spawn::os_user_shell::OsUserShell::new(os_user, backend, fs.clone());
    if let Some(socket) = git_remote_ssh_env_for(fs, os_user).agent_socket() {
        shell = shell.with_agent_socket(socket.to_path_buf());
    }
    Some(shell)
}

/// Verify a registered project's main checkout exists via `shell` (never touching `repo_root`
/// in-process as the daemon user).
pub async fn project_repo_root_for_user_via_shell(
    shell: &dyn tddy_remote_shell::RemoteShell,
    project: &tddy_projects::project_storage::ProjectData,
) -> Result<std::path::PathBuf, Status> {
    let repo_root = std::path::PathBuf::from(&project.main_repo_path);
    let exists = tddy_git::as_user_worktree::check_repo_dir_exists(shell, &repo_root)
        .await
        .map_err(Status::internal)?;
    if !exists {
        return Err(Status::invalid_argument(
            "project main repo path does not exist",
        ));
    }
    Ok(repo_root)
}

/// Verify a registered project's main checkout exists for `os_user`: uses `OsUserShell` when
/// supervised and `os_user != daemon_user`, otherwise checks in-process via [`project_repo_root`].
pub async fn project_repo_root_for_user(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    project: &tddy_projects::project_storage::ProjectData,
    os_user: &str,
) -> Result<std::path::PathBuf, Status> {
    match supervised_shell_for_user(fs, os_user) {
        Some(shell) => project_repo_root_for_user_via_shell(&shell, project).await,
        None => project_repo_root(project),
    }
}

/// Cut or reuse a session's git worktree from `repo_root` into `session_dir` by executing every
/// git command through `shell` while reading/writing `changeset.yaml` in `session_dir`.
pub async fn create_session_worktree_via_shell(
    fs: &dyn tddy_fs_contract::Fs,
    shell: &dyn tddy_remote_shell::RemoteShell,
    repo_root: &Path,
    session_dir: &Path,
    base_ref: Option<&str>,
) -> Result<std::path::PathBuf, Status> {
    use tddy_git::as_user_worktree as shell_git;
    let map_err = |e: String| Status::internal(e);
    let mut cs = tddy_core::read_changeset_on(fs, session_dir)
        .map_err(|e| Status::internal(format!("read changeset: {e}")))?;
    let requested_base = base_ref
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let integration_base_ref = match &requested_base {
        Some(r) => r.clone(),
        None => shell_git::resolve_default_base_ref_via_shell(shell, repo_root)
            .await
            .map_err(map_err)?,
    };
    let user_chain_ref = requested_base.clone();

    if let Some(wf) = cs.workflow.clone() {
        if let Some(intent) = wf.branch_worktree_intent {
            match intent {
                BranchWorktreeIntent::NewBranchFromBase => {
                    let new_name = wf.new_branch_name.clone().ok_or_else(|| {
                        Status::invalid_argument(
                            "workflow.new_branch_name required for new_branch_from_base",
                        )
                    })?;
                    let start = wf
                        .selected_integration_base_ref
                        .as_deref()
                        .unwrap_or(integration_base_ref.as_str());
                    shell_git::fetch_ref_via_shell(shell, repo_root, start)
                        .await
                        .map_err(map_err)?;
                    let worktree_name = cs.worktree_directory_basename().ok_or_else(|| {
                        Status::invalid_argument("no worktree suggestion or name for worktree")
                    })?;
                    let (worktree_path, actual_branch) = shell_git::create_worktree_via_shell(
                        shell,
                        repo_root,
                        &worktree_name,
                        &new_name,
                        Some(start),
                    )
                    .await
                    .map_err(map_err)?;
                    cs.worktree = Some(worktree_path.to_string_lossy().into_owned());
                    cs.branch = Some(actual_branch);
                    cs.repo_path = Some(worktree_path.to_string_lossy().into_owned());
                    cs.effective_worktree_integration_base_ref = Some(integration_base_ref.clone());
                    cs.worktree_integration_base_ref = user_chain_ref.clone();
                    tddy_core::write_changeset_on(fs, session_dir, &cs)
                        .map_err(|e| Status::internal(format!("write changeset: {e}")))?;
                    return Ok(worktree_path);
                }
                BranchWorktreeIntent::WorkOnSelectedBranch => {
                    let branch_name = wf
                        .selected_branch_to_work_on
                        .as_deref()
                        .map(|b| tddy_git::local_branch_name(b).to_string())
                        .filter(|b| !b.is_empty())
                        .ok_or_else(|| {
                            Status::invalid_argument(
                                "workflow.selected_branch_to_work_on required for work_on_selected_branch",
                            )
                        })?;
                    if let Some(existing) = shell_git::find_existing_worktree_for_branch_via_shell(
                        shell,
                        repo_root,
                        &branch_name,
                    )
                    .await
                    .map_err(map_err)?
                    {
                        cs.branch = Some(branch_name.clone());
                        cs.repo_path = Some(existing.to_string_lossy().into_owned());
                        cs.effective_worktree_integration_base_ref =
                            Some(integration_base_ref.clone());
                        cs.worktree_integration_base_ref = user_chain_ref.clone();
                        tddy_core::write_changeset_on(fs, session_dir, &cs)
                            .map_err(|e| Status::internal(format!("write changeset: {e}")))?;
                        return Ok(existing);
                    }
                    let worktree_name = cs.worktree_directory_basename().ok_or_else(|| {
                        Status::invalid_argument("no worktree suggestion or name for worktree")
                    })?;
                    let worktree_path = shell_git::add_worktree_for_existing_branch_via_shell(
                        shell,
                        repo_root,
                        &worktree_name,
                        &branch_name,
                    )
                    .await
                    .map_err(map_err)?;
                    cs.worktree = Some(worktree_path.to_string_lossy().into_owned());
                    cs.branch = Some(branch_name);
                    cs.repo_path = Some(worktree_path.to_string_lossy().into_owned());
                    cs.effective_worktree_integration_base_ref = Some(integration_base_ref.clone());
                    cs.worktree_integration_base_ref = user_chain_ref.clone();
                    tddy_core::write_changeset_on(fs, session_dir, &cs)
                        .map_err(|e| Status::internal(format!("write changeset: {e}")))?;
                    return Ok(worktree_path);
                }
            }
        }
    }

    let branch = cs
        .branch_suggestion
        .clone()
        .or_else(|| cs.branch.clone())
        .or_else(|| {
            cs.name
                .as_ref()
                .map(|n| format!("feature/{}", tddy_git::slugify_for_branch(n)))
        })
        .ok_or_else(|| Status::invalid_argument("no branch suggestion or name for worktree"))?;
    let worktree_name = cs
        .worktree_directory_basename()
        .ok_or_else(|| Status::invalid_argument("no worktree suggestion or name for worktree"))?;
    shell_git::fetch_ref_via_shell(shell, repo_root, &integration_base_ref)
        .await
        .map_err(map_err)?;
    if let Some(existing) =
        shell_git::find_existing_worktree_for_branch_via_shell(shell, repo_root, &branch)
            .await
            .map_err(map_err)?
    {
        cs.branch = Some(branch);
        cs.repo_path = Some(existing.to_string_lossy().into_owned());
        cs.effective_worktree_integration_base_ref = Some(integration_base_ref.clone());
        cs.worktree_integration_base_ref = user_chain_ref.clone();
        tddy_core::write_changeset_on(fs, session_dir, &cs)
            .map_err(|e| Status::internal(format!("write changeset: {e}")))?;
        return Ok(existing);
    }
    let (worktree_path, actual_branch) = shell_git::create_worktree_via_shell(
        shell,
        repo_root,
        &worktree_name,
        &branch,
        Some(integration_base_ref.as_str()),
    )
    .await
    .map_err(map_err)?;
    cs.worktree = Some(worktree_path.to_string_lossy().into_owned());
    cs.branch = Some(actual_branch);
    cs.repo_path = Some(worktree_path.to_string_lossy().into_owned());
    cs.effective_worktree_integration_base_ref = Some(integration_base_ref.clone());
    cs.worktree_integration_base_ref = user_chain_ref;
    tddy_core::write_changeset_on(fs, session_dir, &cs)
        .map_err(|e| Status::internal(format!("write changeset: {e}")))?;
    Ok(worktree_path)
}

/// The `.session.yaml` of a session that is starting now: active, created and updated this instant,
/// and every optional field unset. A caller names what its session type records on top, with struct
/// update syntax, so the fields that differ between session types are the only ones it spells out.
pub fn starting_session_metadata(
    session_id: &str,
    project_id: &str,
    session_type: &str,
) -> tddy_core::SessionMetadata {
    let now = chrono::Utc::now().to_rfc3339();
    tddy_core::SessionMetadata {
        display_name: None,
        effort: None,
        session_id: session_id.to_string(),
        project_id: project_id.to_string(),
        created_at: now.clone(),
        updated_at: now,
        status: "active".to_string(),
        repo_path: None,
        pid: None,
        tool: None,
        livekit_room: None,
        pending_elicitation: false,
        previous_session_id: None,
        session_type: Some(session_type.to_string()),
        model: None,
        cursor_chat_id: None,
        harness_resume_token: None,
        activity_status: None,
        hook_token: None,
        sandbox: None,
        agent: None,
        recipe: None,
        agents: Vec::new(),
        agents_rev: 0,
        legacy_specialized_agents: Vec::new(),
        codebase_daemon_instance_id: None,
        codebase_session_id: None,
        agent_daemon_instance_id: None,
        agent_session_id: None,
        ssh_config_host: None,
        target: None,
        owner_subject: None,
        managed_codebase: false,
        session_role: None,
        tmux_session: None,
        orchestration_mark: None,
        agent_conversations: Vec::new(),
    }
}

/// The orchestrator a starting session answers to, written into its first changeset so the link is
/// on record before its agent is spawned: who may answer its prompts is read from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrchestratorLink {
    pub session_id: String,
    /// The daemon the orchestrator runs on, when that is not the daemon creating the session.
    pub daemon_instance_id: Option<String>,
}

impl OrchestratorLink {
    /// The link a start request names: its `orchestrator_session_id`, on its
    /// `orchestrator_daemon_instance_id` unless that names **this** daemon — by the routing id the
    /// daemon answers the room under (`local_instance_id`) or by the durable id it keeps across
    /// restarts (`local_base_instance_id`), which is what a spawn records. `None` when it names
    /// no orchestrator.
    pub fn of_request(
        orchestrator_session_id: &str,
        orchestrator_daemon_instance_id: &str,
        local_instance_id: &str,
        local_base_instance_id: &str,
    ) -> Option<Self> {
        Some(Self {
            session_id: trim_to_option(orchestrator_session_id)?,
            daemon_instance_id: trim_to_option(orchestrator_daemon_instance_id)
                .filter(|host| host != local_instance_id && host != local_base_instance_id),
        })
    }
}

/// Resolve a starting session's branch intent and write the changeset its worktree setup reads.
///
/// The changeset names the orchestrator a session was started by or a stack child was spawned by, and a managed session's
/// recipe. A managed session also seeds the recipe's start goal, so `changeset.yaml` reflects the
/// workflow position immediately; the per-session controller advances it from there on
/// `transition`. Returns the intent, which decides whether the new branch is pushed.
#[allow(clippy::too_many_arguments)]
pub fn write_initial_changeset(
    fs: &dyn tddy_fs_contract::Fs,
    session_id: &str,
    branch: &tddy_worktree_service::branch_intent::BranchIntentRequest<'_>,
    policy: tddy_worktree_service::branch_intent::BranchIntentPolicy,
    project_main_branch_ref: Option<&str>,
    session_dir: &Path,
    orchestrator: Option<&OrchestratorLink>,
    managed_recipe: Option<&dyn tddy_core::workflow::recipe::WorkflowRecipe>,
) -> Result<BranchWorktreeIntent, Status> {
    let tddy_worktree_service::branch_intent::ResolvedBranchWorkflow { intent, workflow } =
        tddy_worktree_service::branch_intent::resolve_branch_workflow(
            session_id,
            branch,
            policy,
            project_main_branch_ref,
        )?;
    let mut cs = tddy_core::Changeset {
        workflow: Some(workflow),
        orchestrator_session_id: orchestrator.map(|link| link.session_id.clone()),
        orchestrator_daemon_instance_id: orchestrator
            .and_then(|link| link.daemon_instance_id.clone()),
        recipe: managed_recipe.map(|r| r.name().to_string()),
        ..tddy_core::Changeset::default()
    };
    if let Some(recipe) = managed_recipe {
        tddy_core::changeset::update_state(
            &mut cs,
            tddy_core::workflow::ids::WorkflowState::new(recipe.start_goal().as_str()),
        );
    }
    tddy_core::write_changeset_on(fs, session_dir, &cs)
        .map_err(|e| Status::internal(format!("failed to write changeset: {}", e)))?;
    Ok(intent)
}

/// The ssh environment a daemon-run git operation for `os_user` contacts its remote with:
/// the socket of the agent that holds their settled key, when one is found. Everything else
/// is ambient: "looked, found none", and even a lookup that could not be made — a fetch does
/// not necessarily reach a remote over ssh at all (a local or https remote, a key without a
/// passphrase), so refusing the operation over a socket it may never use would break starts
/// that worked before any agent was consulted. A locked key on an ssh remote still fails,
/// naming the remote, the way it did before.
pub fn git_remote_ssh_env_for(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    os_user: &str,
) -> tddy_core::GitRemoteSshEnv {
    use tddy_host_service::ssh_agent::AgentSocketResolver as _;
    match tddy_host_service::ssh_agent::WellKnownAgentSockets::new(fs.clone()).socket_for(os_user) {
        Ok(Some(socket)) => tddy_core::GitRemoteSshEnv::with_agent_socket(socket),
        Ok(None) => tddy_core::GitRemoteSshEnv::ambient(),
        Err(reason) => {
            log::warn!(
                "git_remote_ssh_env_for: could not look for {os_user}'s ssh-agent ({reason}); \
                 fetching with the ambient environment"
            );
            tddy_core::GitRemoteSshEnv::ambient()
        }
    }
}

/// Cut a session's git worktree from `repo_root` into `session_dir` (blocking: a fetch plus
/// `git worktree add`), based on `base_ref` when there is one, under the spawn deadline.
///
/// The fetch runs with `os_user`'s settled ssh environment ([`git_remote_ssh_env_for`]): the
/// daemon's own environment carries no agent above all under a supervisor, so inheriting it
/// offered ssh only the encrypted key file it cannot unlock — the clone had settled the key
/// into the agent, and the fetch that followed it never reached that agent.
pub async fn create_session_worktree(
    git: &GitProgram,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    timeout: Duration,
    op_label: &'static str,
    repo_root: &Path,
    session_dir: &Path,
    base_ref: Option<String>,
    os_user: &str,
) -> Result<std::path::PathBuf, Status> {
    if let Some(shell) = supervised_shell_for_user(fs, os_user) {
        return await_supervised_with_timeout(timeout, op_label, async move {
            create_session_worktree_via_shell(
                &**fs,
                &shell,
                repo_root,
                session_dir,
                base_ref.as_deref(),
            )
            .await
            .map_err(|e| anyhow::anyhow!(e.message))
        })
        .await;
    }
    let repo_root = repo_root.to_path_buf();
    let session_dir = session_dir.to_path_buf();
    let os_user = os_user.to_string();
    let git = git.clone();
    let fs = fs.clone();
    spawn_blocking_with_timeout(timeout, op_label, move || {
        // Resolved here, not on the async runtime: looking for the agent probes sockets,
        // and a slow one must not park a runtime worker outside the spawn deadline.
        let ssh_env = git_remote_ssh_env_for(&fs, &os_user);
        tddy_core::setup_worktree_for_session_with_optional_chain_base_and_ssh_env(
            &git,
            &*fs,
            &repo_root,
            &session_dir,
            base_ref.as_deref(),
            &ssh_env,
        )
        .map_err(|e| anyhow::anyhow!("worktree setup failed: {e}"))
    })
    .await
}

/// Runs blocking clone/spawn work with a wall-clock cap so hung NSS/git/spawn cannot block RPCs forever.
pub async fn spawn_blocking_with_timeout<T: Send + 'static>(
    timeout: Duration,
    op_label: &'static str,
    f: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> Result<T, Status> {
    match tokio::time::timeout(timeout, tokio::task::spawn_blocking(f)).await {
        Ok(Ok(Ok(v))) => Ok(v),
        Ok(Ok(Err(e))) => {
            log::error!("{} failed: {}", op_label, e);
            Err(Status::internal(e.to_string()))
        }
        Ok(Err(join_err)) => Err(Status::internal(join_err.to_string())),
        Err(_elapsed) => {
            log::error!(
                "{} timed out after {}s (spawn_worker_request_timeout_secs); blocking task may still run in the pool",
                op_label,
                timeout.as_secs()
            );
            Err(Status::deadline_exceeded(format!(
                "{}: timed out after {}s (see daemon log: spawner: child I/O paths; if same_user=false, parent blocks until pre_exec/initgroups completes)",
                op_label,
                timeout.as_secs()
            )))
        }
    }
}

/// Await a `tddy-supervisor`-brokered operation under the same deadline the forked spawn backend
/// gets from [`spawn_blocking_with_timeout`].
///
/// An unreachable or refusing supervisor fails the RPC. There is deliberately no local spawn to fall
/// back to: doing the work here would run a session as the daemon's own user, which is the isolation
/// the supervisor exists to provide.
pub async fn await_supervised_with_timeout<T>(
    timeout: Duration,
    op_label: &'static str,
    operation: impl std::future::Future<Output = anyhow::Result<T>>,
) -> Result<T, Status> {
    match tokio::time::timeout(timeout, operation).await {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(e)) => {
            log::error!("{} failed: {:#}", op_label, e);
            Err(Status::internal(format!("{e:#}")))
        }
        Err(_elapsed) => {
            log::error!(
                "{} timed out after {}s (spawn_worker_request_timeout_secs) waiting for tddy-supervisor",
                op_label,
                timeout.as_secs()
            );
            Err(Status::deadline_exceeded(format!(
                "{}: tddy-supervisor did not answer within {}s",
                op_label,
                timeout.as_secs()
            )))
        }
    }
}

/// After a `new_branch_from_base` worktree is created, optionally push the freshly created branch to
/// its remote. Reads the actual created branch from the session's changeset (it may carry a
/// collision suffix), resolves the remote from the persisted integration base ref
/// (`<remote>/<branch>`) — falling back to main-worktree detection then `origin` — runs
/// `git push -u <remote> <branch>` from the worktree, and records `Changeset.remote_pushed = true`.
/// A push failure fails the session start — no silent fallback.
pub async fn push_new_branch_to_origin_if_requested(
    git: &GitProgram,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    create_remote_branch: bool,
    intent: BranchWorktreeIntent,
    session_dir: &Path,
    worktree_path: &Path,
    timeout: Duration,
    os_user: &str,
) -> Result<(), Status> {
    if !create_remote_branch || !matches!(intent, BranchWorktreeIntent::NewBranchFromBase) {
        return Ok(());
    }
    if let Some(shell) = supervised_shell_for_user(fs, os_user) {
        return await_supervised_with_timeout(
            timeout,
            "StartSession: push new branch to remote",
            async move {
                let mut cs = tddy_core::read_changeset_on(&**fs, session_dir)
                    .map_err(|e| anyhow::anyhow!("read changeset for remote push: {e}"))?;
                let branch = cs
                    .branch
                    .clone()
                    .ok_or_else(|| anyhow::anyhow!("no branch recorded after worktree setup"))?;
                let remote = cs
                    .effective_worktree_integration_base_ref
                    .as_deref()
                    .and_then(|r| r.split_once('/').map(|(remote, _)| remote.to_string()))
                    .unwrap_or_else(|| "origin".to_string());
                tddy_git::as_user_worktree::push_branch_via_shell(
                    &shell,
                    worktree_path,
                    &remote,
                    &branch,
                )
                .await
                .map_err(|e| anyhow::anyhow!(e))?;
                cs.remote_pushed = true;
                tddy_core::write_changeset_on(&**fs, session_dir, &cs)
                    .map_err(|e| anyhow::anyhow!("write changeset after remote push: {e}"))?;
                Ok(())
            },
        )
        .await;
    }
    let session_dir = session_dir.to_path_buf();
    let worktree_path = worktree_path.to_path_buf();
    let os_user = os_user.to_string();
    let git = git.clone();
    let fs = fs.clone();
    spawn_blocking_with_timeout(
        timeout,
        "StartSession: push new branch to remote",
        move || {
            let ssh_env = git_remote_ssh_env_for(&fs, &os_user);
            let mut cs = tddy_core::read_changeset_on(&*fs, &session_dir)
                .map_err(|e| anyhow::anyhow!("read changeset for remote push: {e}"))?;
            let branch = cs
                .branch
                .clone()
                .ok_or_else(|| anyhow::anyhow!("no branch recorded after worktree setup"))?;
            // Resolve the remote from the persisted integration base ref (`<remote>/<branch>`),
            // falling back to main-worktree detection then `origin` as the last resort.
            let remote = cs
                .effective_worktree_integration_base_ref
                .as_deref()
                .and_then(|r| r.split_once('/').map(|(remote, _)| remote.to_string()))
                .or_else(|| tddy_core::worktree::detect_default_remote_name(&git, &worktree_path))
                .unwrap_or_else(|| "origin".to_string());
            tddy_core::worktree::push_new_branch_to_remote_with_ssh_env(
                &git,
                &worktree_path,
                &branch,
                &remote,
                &ssh_env,
            )
            .map_err(|e| anyhow::anyhow!(e))?;
            cs.remote_pushed = true;
            tddy_core::write_changeset_on(&*fs, &session_dir, &cs)
                .map_err(|e| anyhow::anyhow!("write changeset after remote push: {e}"))?;
            Ok(())
        },
    )
    .await
}

/// Derives the agent and recipe to relaunch a resumed session with, from its persisted
/// `.session.yaml`. Empty/whitespace-only values are treated as absent (`None`), mirroring the
/// spawner's trimming, so a legacy session with no persisted agent/recipe restores as `None`.
pub fn resume_agent_and_recipe(
    metadata: &tddy_core::SessionMetadata,
) -> (Option<String>, Option<String>) {
    (
        metadata.agent.as_deref().and_then(trim_to_option),
        metadata.recipe.as_deref().and_then(trim_to_option),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_orchestrator_on_this_daemon_is_linked_without_a_host_by_its_routing_id() {
        // Given a start naming the orchestrator by the id the local daemon answers the room under
        let link = OrchestratorLink::of_request(
            "01a20f10-orchestrator",
            "host-a-1795584871480",
            "host-a-1795584871480",
            "host-a",
        );

        // Then the link names no host: the orchestrator runs where the session does
        assert_eq!(
            link.map(|link| (link.session_id, link.daemon_instance_id)),
            Some(("01a20f10-orchestrator".to_string(), None))
        );
    }

    #[test]
    fn an_orchestrator_on_this_daemon_is_linked_without_a_host_by_its_durable_id() {
        // Given a start naming the orchestrator by the id its daemon keeps across restarts — the
        // id a spawn records — which is not the routing id the daemon answers the room under
        let link = OrchestratorLink::of_request(
            "01a20f10-orchestrator",
            "host-a",
            "host-a-1795584871480",
            "host-a",
        );

        // Then the link still names no host, or every record this daemon's own sessions produce
        // would have it relaying to itself
        assert_eq!(
            link.map(|link| (link.session_id, link.daemon_instance_id)),
            Some(("01a20f10-orchestrator".to_string(), None))
        );
    }

    #[test]
    fn an_orchestrator_on_another_daemon_keeps_that_daemons_host() {
        // Given a start naming an orchestrator on host-b, seen from host-a
        let link = OrchestratorLink::of_request(
            "01a20f10-orchestrator",
            "host-b",
            "host-a-1795584871480",
            "host-a",
        );

        // Then the link names host-b, which is where the reports must reach
        assert_eq!(
            link.map(|link| (link.session_id, link.daemon_instance_id)),
            Some((
                "01a20f10-orchestrator".to_string(),
                Some("host-b".to_string())
            ))
        );
    }
}
