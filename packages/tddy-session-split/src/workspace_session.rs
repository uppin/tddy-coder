//! Workspace session type: git worktree-backed, tool-only (no PTY, no LiveKit bridge).
//!
//! A workspace session provides a git worktree and exposes it exclusively via
//! `ExecuteTool` RPCs. It is lighter than a `claude-cli` session: no PTY is spawned,
//! no LiveKit bridge is created, and no agent process runs.

use std::path::{Path, PathBuf};
use tddy_git_exec_contract::GitProgram;

use tddy_core::output::SESSIONS_SUBDIR;
use tddy_rpc::{Response, Status};
use tddy_service::proto::session::StartSessionResponse;

/// The branch a workspace session's worktree is cut on, as asked for by the request that created it.
///
/// A workspace session is also the codebase half of a split session
/// (docs/ft/daemon/remote-managed-worktree.md), where the caller chose a branch in the new-session
/// form and expects the agent to find it — so the intent travels with the forwarded request rather
/// than being reinvented on the codebase host.
#[derive(Debug, Default, Clone)]
pub struct WorkspaceBranchIntent<'a> {
    pub branch_worktree_intent: &'a str,
    pub new_branch_name: &'a str,
    pub selected_integration_base_ref: &'a str,
    pub selected_branch_to_work_on: &'a str,
}

/// The agent session, on another daemon, that a `workspace` session is being created to hold the
/// worktree for.
///
/// Persisted with the session because it is what makes a tool withdrawal on this checkout
/// enforceable: the tool is refused inside the jail the *agent* half runs, so a checkout no agent
/// works in can enforce nothing ([`tddy_core::paired_agent`]). `None` for a standalone
/// workspace session and for an agent clone's mirror, neither of which has an agent anywhere.
#[derive(Debug, Clone)]
pub struct PairedAgentSession {
    pub daemon_instance_id: String,
    pub session_id: String,
}

/// Where a placement runs when it runs on a target: the target itself and who reached it, both
/// recorded with the session — the record a delete reads to remove the checkout there, as it does
/// for an agent session on a target.
#[derive(Debug, Clone)]
pub struct OnTarget {
    pub target: tddy_core::SessionTarget,
    pub owner_subject: String,
}

/// The cut of a workspace session's worktree on its target: `tddy-agent-launch`'s
/// `remote_worktree_through`, which reads the changeset this module writes and records the branch
/// it cut. A port because the shell that reaches the target and the start's progress sink it
/// reports through live in the launcher, above this crate.
#[async_trait::async_trait]
pub trait RemoteWorkspaceCut: Send + Sync {
    /// Cut the worktree from the project cloned at `git_url` on the target, on the branch the
    /// session's changeset resolved, from `base_ref` when the start named one, and return its
    /// path there.
    async fn cut(&self, git_url: &str, base_ref: Option<String>) -> Result<PathBuf, Status>;
}

/// Where a `workspace` session runs, resolved from its request by the caller
/// (`tddy-agent-launch`'s `workspace_placement`).
///
/// Two of the four placements need a registered project — a worktree is cut from its repository,
/// on this host or on the target — and two adopt a directory the daemon did not create, which
/// needs nothing looked up and is never removed by the daemon.
pub enum WorkspacePlacement {
    /// A worktree cut on this host from the project's repository.
    Cut,
    /// A worktree cut on this host through an injected [`crate::worktree_cut::WorktreeCut`] port.
    CutLocal {
        cut: std::sync::Arc<dyn crate::worktree_cut::WorktreeCut>,
        timeout: std::time::Duration,
    },
    /// A worktree cut on the start's target through `cut`.
    CutOnTarget {
        on: OnTarget,
        cut: std::sync::Arc<dyn RemoteWorkspaceCut>,
    },
    /// A directory adopted as it is: recorded as the session's `repo_path`, never removed by the
    /// daemon — close and delete leave it with what it held.
    Adopt(PathBuf),
    /// The home directory, of the OS user or of the target's login when `on` names a target.
    /// Recorded the way [`WorkspacePlacement::Adopt`] is: never removed by the daemon.
    Home { path: PathBuf, on: Option<OnTarget> },
}

/// Create a workspace session: resolve the project, create a git worktree, write `.session.yaml`.
///
/// **No room is opened here.** A session room belongs to the daemon running a session's *agent*
/// (`docs/ft/daemon/session-room.md`, Roles), and a workspace session has no
/// agent — it is a checkout, either standalone or the codebase half of a split session whose agent
/// lives on another daemon entirely. Hosting a room here would put it on the one participant that
/// has nobody to serve, and would name it after a session the agent's daemon does not own.
///
/// `sandbox` is recorded in the metadata, not acted on here: it is what every later tool dispatch
/// reads to decide whether a call goes to this session's jail or to its worktree on the bare host
/// (`docs/ft/daemon/remote-codebase-mode.md` § Workspace tool sandbox). The jail is provisioned by
/// the caller, once the roster is seeded and the index — which reads the host worktree directly —
/// is built.
#[allow(clippy::too_many_arguments)]
pub async fn start_workspace_session(
    git: &GitProgram,
    os_user: &str,
    session_id: &str,
    sessions_base: PathBuf,
    project_id: &str,
    placement: &WorkspacePlacement,
    branch: &WorkspaceBranchIntent<'_>,
    paired_agent: Option<&PairedAgentSession>,
    sandbox: bool,
    tddy_data_dir: &Path,
    orchestrator: Option<&crate::service_util::OrchestratorLink>,
) -> Result<Response<StartSessionResponse>, Status> {
    start_workspace_session_on(
        git,
        &tddy_fs::DiskFs,
        os_user,
        session_id,
        sessions_base,
        project_id,
        placement,
        branch,
        paired_agent,
        sandbox,
        tddy_data_dir,
        orchestrator,
    )
    .await
}

/// [`start_workspace_session`] through the filesystem port.
#[allow(clippy::too_many_arguments)]
pub async fn start_workspace_session_on(
    git: &GitProgram,
    fs: &dyn tddy_fs::Fs,
    os_user: &str,
    session_id: &str,
    sessions_base: PathBuf,
    project_id: &str,
    placement: &WorkspacePlacement,
    branch: &WorkspaceBranchIntent<'_>,
    paired_agent: Option<&PairedAgentSession>,
    sandbox: bool,
    tddy_data_dir: &Path,
    orchestrator: Option<&crate::service_util::OrchestratorLink>,
) -> Result<Response<StartSessionResponse>, Status> {
    let project_id = project_id.trim();
    let session_dir = sessions_base.join(SESSIONS_SUBDIR).join(session_id);

    // Resolved before anything is created: a branch intent this daemon cannot honour is a malformed
    // request, and a request refused after a session directory exists leaves the caller — which for
    // a split session is another daemon — to clean up something it never wanted. The cut placements
    // resolve a registered project: the worktree is cut from its repository, and its recorded
    // default branch is a new branch's base. An adopted directory and the home directory resolve
    // neither — the daemon did not create them, and nothing about them is looked up.
    let (cut_from, workflow) = match placement {
        WorkspacePlacement::Cut
        | WorkspacePlacement::CutLocal { .. }
        | WorkspacePlacement::CutOnTarget { .. } => {
            if project_id.is_empty() {
                return Err(Status::invalid_argument(
                    "project_id is required for workspace sessions",
                ));
            }
            let (_, project) =
                crate::service_util::find_registered_project(tddy_data_dir, os_user, project_id)?;
            let repo_root =
                crate::service_util::project_repo_root_for_user(&project, os_user).await?;
            let workflow = tddy_worktree_service::branch_intent::resolve_branch_workflow(
                session_id,
                &tddy_worktree_service::branch_intent::BranchIntentRequest {
                    branch_worktree_intent: branch.branch_worktree_intent,
                    new_branch_name: branch.new_branch_name,
                    selected_integration_base_ref: branch.selected_integration_base_ref,
                    selected_branch_to_work_on: branch.selected_branch_to_work_on,
                },
                tddy_worktree_service::branch_intent::BranchIntentPolicy::workspace(),
                project.main_branch_ref.as_deref(),
            )?
            .workflow;
            (Some((project, repo_root)), Some(workflow))
        }
        WorkspacePlacement::Adopt(_) | WorkspacePlacement::Home { .. } => (None, None),
    };

    // Create session directory.
    fs.create_dir_all(&session_dir)
        .map_err(|e| Status::internal(format!("failed to create session dir: {}", e)))?;

    // The changeset the placement's cut reads — and what the session records about where it runs:
    // a cut records the worktree the cut made (`setup_worktree_for_session…` and the remote cut's
    // own recording), while an adopted directory records only its path — a directory the daemon
    // did not create is never one it removes (`records_its_own_worktree`).
    let mut cs = tddy_core::Changeset {
        workflow: workflow.clone(),
        orchestrator_session_id: orchestrator.map(|link| link.session_id.clone()),
        orchestrator_daemon_instance_id: orchestrator
            .and_then(|link| link.daemon_instance_id.clone()),
        ..Default::default()
    };
    match placement {
        WorkspacePlacement::Adopt(adopted) | WorkspacePlacement::Home { path: adopted, .. } => {
            cs.repo_path = Some(adopted.to_string_lossy().into_owned());
        }
        WorkspacePlacement::Cut
        | WorkspacePlacement::CutLocal { .. }
        | WorkspacePlacement::CutOnTarget { .. } => {}
    }
    tddy_core::write_changeset_on(&tddy_fs::DiskFs, &session_dir, &cs)
        .map_err(|e| Status::internal(format!("failed to write changeset: {}", e)))?;

    // The checkout the session runs in: cut for it, or adopted as it is.
    let repo_path = match placement {
        WorkspacePlacement::Cut => {
            let repo_root = cut_from
                .as_ref()
                .map(|(_, repo_root)| repo_root.clone())
                .expect("a cut resolves its project");
            // Create the real git worktree (blocking: involves git fetch + git worktree add).
            let session_dir_clone = session_dir.clone();
            let base_ref = Some(branch.selected_integration_base_ref.trim())
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let base_ref_for_shell = base_ref.clone();
            if let Some(shell) = crate::service_util::supervised_shell_for_user(os_user) {
                crate::service_util::create_session_worktree_via_shell(
                    &shell,
                    &repo_root,
                    &session_dir,
                    base_ref_for_shell.as_deref(),
                )
                .await?
            } else {
                let os_user = os_user.to_string();
                let git = git.clone();
                tokio::task::spawn_blocking(move || {
                    let ssh_env = crate::service_util::git_remote_ssh_env_for(&os_user);
                    tddy_core::setup_worktree_for_session_with_optional_chain_base_and_ssh_env(
                        &git,
                        &tddy_fs::DiskFs,
                        &repo_root,
                        &session_dir_clone,
                        base_ref.as_deref(),
                        &ssh_env,
                    )
                    .map_err(|e| anyhow::anyhow!("worktree setup failed: {}", e))
                })
                .await
                .map_err(|join_err| Status::internal(join_err.to_string()))?
                .map_err(|e: anyhow::Error| Status::internal(e.to_string()))?
            }
        }
        WorkspacePlacement::CutLocal { cut, timeout } => {
            let repo_root = cut_from
                .as_ref()
                .map(|(_, repo_root)| repo_root.clone())
                .expect("a cut resolves its project");
            let base_ref = Some(branch.selected_integration_base_ref.trim())
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            cut.cut(
                *timeout,
                "start_workspace_session: create worktree",
                &repo_root,
                &session_dir,
                base_ref,
                os_user,
            )
            .await?
        }
        WorkspacePlacement::CutOnTarget { cut, .. } => {
            let git_url = cut_from
                .as_ref()
                .map(|(project, _)| project.git_url.clone())
                .expect("a cut resolves its project");
            let base_ref = Some(branch.selected_integration_base_ref.trim())
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            cut.cut(&git_url, base_ref).await?
        }
        WorkspacePlacement::Adopt(adopted) | WorkspacePlacement::Home { path: adopted, .. } => {
            adopted.clone()
        }
    };

    // Write .session.yaml — no PID (no agent process for workspace sessions).
    let on = match placement {
        WorkspacePlacement::CutOnTarget { on, .. } => Some(on),
        WorkspacePlacement::Home { on, .. } => on.as_ref(),
        WorkspacePlacement::Cut
        | WorkspacePlacement::CutLocal { .. }
        | WorkspacePlacement::Adopt(_) => None,
    };
    let meta = tddy_core::SessionMetadata {
        repo_path: Some(repo_path.to_string_lossy().to_string()),
        // `Some(true)` or nothing: an unsandboxed session is written the way every workspace
        // session was written before jails existed, so "no jail" reads the same whether the flag
        // was declined or predates it.
        sandbox: sandbox.then_some(true),
        // The back-pointer is written with the session, not stamped on later: an attach that lands
        // between the worktree being cut and a second write would read a session no agent is paired
        // with and refuse the very withdrawal this placement exists to enforce.
        agent_daemon_instance_id: paired_agent.map(|a| a.daemon_instance_id.clone()),
        agent_session_id: paired_agent.map(|a| a.session_id.clone()),
        // A target placement records the target and who reached it, so a delete removes the
        // checkout there the way it does for an agent session on a target.
        target: on.map(|on| on.target.clone()),
        owner_subject: on.map(|on| on.owner_subject.clone()),
        ..crate::service_util::starting_session_metadata(
            session_id,
            project_id,
            tddy_coding_agent_specs::NO_AGENT_SESSION_TYPE,
        )
    };
    tddy_core::write_session_metadata_on(&tddy_fs::DiskFs, &session_dir, &meta)
        .map_err(|e| Status::internal(format!("failed to write session metadata: {}", e)))?;

    log::info!(
        target: "tddy_daemon::workspace_session",
        "started workspace session {} worktree={} user={}",
        session_id,
        repo_path.display(),
        os_user
    );

    // Three empty LiveKit fields, as before this daemon hosted rooms at all: a workspace session is
    // a checkout, and there is nothing here for a participant to join.
    let (livekit_room, livekit_url, livekit_server_identity) =
        (String::new(), String::new(), String::new());
    Ok(Response::new(StartSessionResponse {
        session_id: session_id.to_string(),
        livekit_room,
        livekit_url,
        livekit_server_identity,
        branch_conflict: None,
    }))
}

/// Create the checkout an **agent clone** reads: a detached worktree at the project's current
/// `HEAD`, under the session directory (`docs/ft/daemon/session-agent-roster.md` § Clones).
///
/// Still a `workspace` session — listable, deletable, and provisioned from the same project registry
/// as any other — but deliberately **not** built by [`start_workspace_session`]'s branch workflow,
/// for three reasons:
///
/// - **A mirror has no branch of its own.** The sync resets it onto the facilitating session's
///   `HEAD` and fills it from that session's WIP tree on its first tick, so a branch cut here would
///   be moved off moments later — and a *named* one would show up in `git branch` of a repository
///   the operator shares with their own work.
/// - **A clone needs no remote.** The branch workflow fetches a remote-tracking integration base
///   (`origin/main`) before it can cut anything; everything a mirror will ever hold comes from the
///   session's WIP ref instead, so requiring a remote would refuse a perfectly mirrorable project.
/// - **It belongs under the sessions base, not under the project.** The checkout goes inside the
///   session directory so it is removed with the session, and so an operator looking at their
///   project does not find another agent's checkout beside their own.
pub async fn start_agent_clone_session(
    git: &GitProgram,
    os_user: &str,
    session_id: &str,
    sessions_base: PathBuf,
    project_id: &str,
    tddy_data_dir: &Path,
) -> Result<Response<StartSessionResponse>, Status> {
    start_agent_clone_session_on(
        git,
        &tddy_fs::DiskFs,
        os_user,
        session_id,
        sessions_base,
        project_id,
        tddy_data_dir,
    )
    .await
}

/// [`start_agent_clone_session`] through the filesystem port.
pub async fn start_agent_clone_session_on(
    git: &GitProgram,
    fs: &dyn tddy_fs::Fs,
    os_user: &str,
    session_id: &str,
    sessions_base: PathBuf,
    project_id: &str,
    tddy_data_dir: &Path,
) -> Result<Response<StartSessionResponse>, Status> {
    let project_id = project_id.trim();
    if project_id.is_empty() {
        return Err(Status::invalid_argument(
            "project_id is required for an agent clone",
        ));
    }
    let (_, project) =
        crate::service_util::find_registered_project(tddy_data_dir, os_user, project_id)?;
    let repo_root = crate::service_util::project_repo_root_for_user(&project, os_user).await?;

    let session_dir = sessions_base.join(SESSIONS_SUBDIR).join(session_id);
    fs.create_dir_all(&session_dir)
        .map_err(|e| Status::internal(format!("failed to create session dir: {e}")))?;
    // Named after the session rather than a fixed `clone`, because git names a worktree by its
    // final path component and refuses a second one under a name it already holds — two sessions
    // mirrored from the same project on this host would collide on the first.
    let worktree_path = session_dir.join(format!("clone-{session_id}"));

    let repo_root_for_git = repo_root.clone();
    let worktree_for_git = worktree_path.clone();
    let git = git.clone();
    tokio::task::spawn_blocking(move || {
        // Detached: see the type's note. `HEAD` is the project's own tip, which is only a
        // starting point — the mirror's first restore moves it to the session's.
        let output = git
            .command()
            .args([
                "worktree",
                "add",
                "--detach",
                &worktree_for_git.to_string_lossy(),
                "HEAD",
            ])
            .current_dir(&repo_root_for_git)
            .output()
            .map_err(|e| format!("could not run git worktree add: {e}"))?;
        match output.status.success() {
            true => Ok(()),
            false => Err(format!(
                "git worktree add failed in {}: {}",
                repo_root_for_git.display(),
                String::from_utf8_lossy(&output.stderr).trim_end()
            )),
        }
    })
    .await
    .map_err(|join_err| Status::internal(join_err.to_string()))?
    .map_err(Status::internal)?;

    let meta = tddy_core::SessionMetadata {
        repo_path: Some(worktree_path.to_string_lossy().to_string()),
        ..crate::service_util::starting_session_metadata(
            session_id,
            project_id,
            tddy_coding_agent_specs::NO_AGENT_SESSION_TYPE,
        )
    };
    tddy_core::write_session_metadata_on(&tddy_fs::DiskFs, &session_dir, &meta)
        .map_err(|e| Status::internal(format!("failed to write session metadata: {e}")))?;

    log::info!(
        target: "tddy_daemon::workspace_session",
        "started agent clone session {} worktree={} user={}",
        session_id,
        worktree_path.display(),
        os_user
    );

    Ok(Response::new(StartSessionResponse {
        session_id: session_id.to_string(),
        livekit_room: String::new(),
        livekit_url: String::new(),
        livekit_server_identity: String::new(),
        branch_conflict: None,
    }))
}

use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_daemon_sandbox::workspace_tool_sandbox::WorkspaceSandboxSpec;
pub use tddy_session_agents::peer_session_answer::resolve_worktree_root_for_session;

/// What `session_id`'s jail is built over: the session's own directory, and the checkout that is
/// the only part of this host inside it.
///
/// One definition for the start that first provisions the jail and the dispatch that rebuilds it,
/// so a replacement confines exactly what the original did. Read from `.session.yaml` rather than
/// taken from the caller, for the same reason every other routing decision about a jailed session
/// is.
pub fn workspace_sandbox_spec(
    sessions_base: &Path,
    session_id: &str,
) -> Result<WorkspaceSandboxSpec, Status> {
    Ok(WorkspaceSandboxSpec {
        session_id: session_id.to_string(),
        session_dir: unified_session_dir_path(sessions_base, session_id),
        worktree_path: tddy_session_agents::peer_session_answer::resolve_worktree_root_for_session(
            &tddy_fs::DiskFs,
            sessions_base,
            session_id,
        )?,
    })
}
