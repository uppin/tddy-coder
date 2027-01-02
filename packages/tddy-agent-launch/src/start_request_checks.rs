use crate::svc_ensure_project_available_for_start::StartHandles;
use std::path::Path;

use tddy_changeset_api::api::session_github_source::{
    write_session_github_source_on, SessionGithubSource,
};

use tddy_daemon_kernel::user_paths::projects_path_for_user;
use tddy_session_split::service_util;

use tddy_coding_agent_specs::api::session_type::LaunchKind;
use tddy_coding_agent_specs::{Capability, CodingAgentSpec};
use tddy_rpc::Status;

use tddy_service_interface::proto::session::{BranchConflict, StartSessionResponse};
use tddy_service_interface::proto::session::{GithubSource, StartSessionRequest};

use crate::launch_ports::LaunchSessions;
use crate::start_keepalive::{with_keepalive, START_KEEPALIVE_INTERVAL};
use tddy_projects::project_storage::ProjectData;
use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;

/// The request a start is forwarded to a peer with: a request that names no GitHub source names
/// this host's own project setting (`local_row`), so the peer acts the same way even if its copy of
/// the project was never set. A request that already names one keeps it; with no local row there is
/// nothing to name.
pub fn forwarded_start_request(
    req: &StartSessionRequest,
    local_row: Option<&ProjectData>,
) -> StartSessionRequest {
    let mut forwarded = req.clone();
    if req.github_source() == GithubSource::Unspecified {
        if let Some(row) = local_row {
            forwarded.set_github_source(if row.local_gh {
                GithubSource::LocalGh
            } else {
                GithubSource::Vault
            });
        }
    }
    forwarded
}
/// Record the GitHub source a start named in the new session's directory, so its resumes act the
/// same way; a start that named none records nothing, and its resumes read this host's row again.
pub(crate) fn record_requested_github_source(
    fs: &dyn tddy_fs_contract::Fs,
    req: &StartSessionRequest,
    session_dir: &Path,
) -> Result<(), Status> {
    let source = match req.github_source() {
        GithubSource::Unspecified => return Ok(()),
        GithubSource::Vault => SessionGithubSource::Vault,
        GithubSource::LocalGh => SessionGithubSource::LocalGh,
    };
    fs.create_dir_all(session_dir)
        .map_err(|e| Status::internal(format!("failed to create session dir: {e}")))?;
    write_session_github_source_on(fs, session_dir, source)
        .map_err(|e| Status::internal(format!("failed to record the session's GitHub source: {e}")))
}

/// `legacy_connect` selects the previous many-call path for a start or resume on a
/// target; without a target there is nothing to connect to, so naming it is refused
/// as malformed, naming the field. Never chosen for the caller.
pub(crate) fn refuse_legacy_connect_without_a_target(
    has_target: bool,
    legacy_connect: bool,
) -> Result<(), Status> {
    if legacy_connect && !has_target {
        return Err(Status::invalid_argument(
            "legacy_connect needs a target: it selects the previous many-call path for a start or resume on a Coder or SSH target",
        ));
    }
    Ok(())
}

/// A start naming a target together with a placement that puts the agent or its code somewhere
/// else is refused before anything is created, `INVALID_ARGUMENT` naming both: a managed codebase
/// (the agent would reach the code only through daemon tools, with nothing installed on the
/// target), a sandbox or sandboxed codebase (a jail on this host), a split placement
/// (`codebase_daemon_instance_id` or `split_agent`: the worktree on another daemon), or an ssh
/// exec host (`ssh_config_host`: the agent on this host, its tools there — the other ssh mode).
/// A target naming no machine, or an ssh target naming no alias, is refused the same way.
pub(crate) fn refuse_a_target_combination(req: &StartSessionRequest) -> Result<(), Status> {
    let target = crate::remote_agent_launch::session_target_of_proto(req.target.as_ref())
        .map_err(|e| Status::invalid_argument(e.to_string()))?;
    let Some(_target) = target else {
        // `#target-key` 1/3: forwarding the operator's ssh agent is a choice about how a target
        // is reached, so a start without a target that asks for it is a mistake, not a no-op.
        if req.forward_ssh_agent {
            return Err(Status::invalid_argument(
                "forward_ssh_agent needs a target: the operator's ssh agent is forwarded to the target the session runs on",
            ));
        }
        refuse_legacy_connect_without_a_target(false, req.legacy_connect)?;
        return Ok(());
    };
    let refused = |field: &str, reason: &str| {
        Status::invalid_argument(format!("target cannot be combined with {field}: {reason}"))
    };
    if req.managed_codebase {
        return Err(refused(
            "managed_codebase",
            "a target session's agent runs on the target with its own tools, not through a managed codebase",
        ));
    }
    if req.sandbox {
        return Err(refused(
            "sandbox",
            "a target session's agent runs on the target, not in a jail on this host",
        ));
    }
    if req.sandboxed_codebase {
        return Err(refused(
            "sandboxed_codebase",
            "a target session's agent runs on the target, not beside a jailed checkout on this host",
        ));
    }
    if !req.codebase_daemon_instance_id.trim().is_empty() {
        return Err(refused(
            "codebase_daemon_instance_id",
            "a target session's worktree is on its target, not on another daemon",
        ));
    }
    if req.split_agent.is_some() {
        return Err(refused(
            "split_agent",
            "a target session's agent runs on its target, not beside a worktree on another daemon",
        ));
    }
    if !req.ssh_config_host.trim().is_empty() {
        return Err(refused(
            "ssh_config_host",
            "ssh_config_host keeps the agent on this host and runs its tools on the ssh host; a target runs the agent itself there",
        ));
    }
    Ok(())
}

/// A start of a CLI coding agent that cannot be served is refused before anything is created: a
/// managed codebase is refused, `INVALID_ARGUMENT` naming the agent, for a spec that does not declare
/// `managed_workflow` (`#agent-tools 14/19`). A sandboxed start's placement is the spec's own refusal
/// (`LaunchSessions::require_sandbox_placement`), checked by the caller.
pub(crate) fn refuse_an_unsupported_cli_session_start(
    spec: &CodingAgentSpec,
    session_type: &str,
    req: &StartSessionRequest,
) -> Result<(), Status> {
    if req.managed_codebase && !spec.has(Capability::ManagedWorkflow) {
        return Err(Status::invalid_argument(format!(
            "managed_codebase is not supported for {session_type} sessions: {} declares no \
             managed_workflow",
            spec.id
        )));
    }
    Ok(())
}

/// Whether this start's agent runs in tmux, resolving the caller's tri-state choice
/// (`StartSessionRequest.run_in_tmux`, a `BoolValue`): `true` runs in tmux, `false` never does,
/// and an unset choice is the caller's default — a start naming a target (Coder or SSH) runs in
/// tmux, a start on this host does not (`#target-tmux-default` 1/2).
pub(crate) fn effective_run_in_tmux(req: &StartSessionRequest) -> bool {
    match req.run_in_tmux {
        Some(explicit) => explicit,
        None => names_a_target(req.target.as_ref()),
    }
}

/// Whether a start names a machine the daemon reaches through a remote shell. A target proto that
/// names no usable machine — no kind, or an ssh alias that is empty — names none: the start is
/// refused as malformed by [`refuse_a_target_combination`] before anything is created, so its
/// tmux resolution reads it as naming no target and the target's own refusal is what the caller
/// sees.
fn names_a_target(target: Option<&tddy_service_interface::proto::session::SessionTarget>) -> bool {
    crate::remote_agent_launch::session_target_of_proto(target)
        .map(|target| target.is_some())
        .unwrap_or(false)
}

/// Whether `session_type` is a CLI agent's — declared with an `agent_cli` launch — which runs its
/// agent in tmux when asked. Any other type ignores `run_in_tmux`.
fn runs_in_tmux(session_type: &str, agents: Option<&crate::spec_launch::HostCodingAgents>) -> bool {
    agents
        .and_then(|agents| agents.agents().for_session_type(session_type))
        .is_some()
}

/// A start that asks for a tmux-run agent together with a placement that is not a plain agent on
/// this host is refused before anything is created, for every CLI agent's session type, naming the
/// conflict:
///
/// - `sandbox` confines the agent in its own jail, which a tmux session on the host is not;
/// - `sandboxed_codebase` withdraws the agent's native tools and jails the code, so there is no host
///   agent to run in tmux;
/// - `codebase_daemon_instance_id` (split placement) puts the worktree on another daemon, while the
///   tmux session is as this host's OS user in a local worktree.
pub(crate) fn refuse_a_conflicting_tmux_run_start(
    req: &StartSessionRequest,
    agents: Option<&crate::spec_launch::HostCodingAgents>,
) -> Result<(), Status> {
    if !effective_run_in_tmux(req) || !runs_in_tmux(req.session_type.trim(), agents) {
        return Ok(());
    }
    if req.sandbox {
        return Err(Status::invalid_argument(
            "run_in_tmux cannot be combined with sandbox: a sandboxed agent runs in its own jail, \
             not in a tmux session on the host",
        ));
    }
    if req.sandboxed_codebase {
        return Err(Status::invalid_argument(
            "run_in_tmux cannot be combined with sandboxed_codebase: that placement withdraws the \
             agent's native tools and jails the code, so there is no agent on the host to run in tmux",
        ));
    }
    let codebase_host = req.codebase_daemon_instance_id.trim();
    if !codebase_host.is_empty() {
        return Err(Status::invalid_argument(format!(
            "run_in_tmux cannot be combined with codebase_daemon_instance_id {codebase_host:?}: a \
             split session's worktree is on another daemon, and a tmux session runs in a worktree \
             on this host"
        )));
    }
    Ok(())
}

/// An agent that declares `requires_model` always needs a model: a start naming its session type
/// without one is refused before anything is created.
pub(crate) fn refuse_a_cli_start_without_a_model(
    req: &StartSessionRequest,
    agents: Option<&crate::spec_launch::HostCodingAgents>,
) -> Result<(), Status> {
    let session_type = req.session_type.trim();
    let requires_model = agents
        .and_then(|agents| agents.agents().for_session_type(session_type))
        .is_some_and(|spec| spec.has(tddy_coding_agent_specs::Capability::RequiresModel));
    if requires_model && req.model.trim().is_empty() {
        return Err(Status::invalid_argument(format!(
            "model is required for {session_type} sessions"
        )));
    }
    Ok(())
}

/// A start naming an effort its agent cannot take is refused before anything is created
/// (`#orchestrators` 3/11), `INVALID_ARGUMENT`: a level the agent's spec does not declare, naming
/// the agent and its levels, and any level for an agent whose spec declares none, naming the agent.
/// An empty effort (the agent's own default) is admitted for every agent.
pub fn refuse_an_effort_the_agent_cannot_take(
    req: &StartSessionRequest,
    agents: Option<&crate::spec_launch::HostCodingAgents>,
) -> Result<(), Status> {
    let effort = req.effort.trim();
    if effort.is_empty() {
        return Ok(());
    }
    let session_type = req.session_type.trim();
    let Some(spec) = agents.and_then(|agents| agents.agents().for_session_type(session_type))
    else {
        return Err(Status::invalid_argument(format!(
            "effort is not supported for {session_type} sessions: they run no coding agent"
        )));
    };
    let Some(slot) = spec.effort() else {
        return Err(Status::invalid_argument(format!(
            "effort is not supported for {session_type} sessions: {} declares no effort levels",
            spec.id
        )));
    };
    if slot.levels.iter().any(|level| level == effort) {
        return Ok(());
    }
    Err(Status::invalid_argument(format!(
        "effort {effort:?} is not one of {}'s effort levels ({})",
        spec.id,
        slot.levels.join(", ")
    )))
}

/// The name `req` asks its session to be created with, normalised; `None` for an unnamed start. A
/// name the rules refuse (`tddy_changeset_format::session_display_name`) refuses the start, before
/// anything is created.
pub(crate) fn requested_display_name(req: &StartSessionRequest) -> Result<Option<String>, Status> {
    tddy_changeset_format::session_display_name::normalize_display_name(&req.display_name)
        .map_err(|e| Status::invalid_argument(e.to_string()))
}

/// Refuse a name on a session whose type is declared with the `tddy_coder` launch: its
/// `.session.yaml` is written by its own `tddy-coder` process after it is spawned, so a name this
/// daemon recorded would race that write and be lost. Rename it once it runs.
///
/// TODO(session-display-name): pass the name to the spawned `tddy-coder`, which records it in
/// `write_initial_tool_session_metadata`.
pub(crate) fn refuse_a_named_tool_start(
    req: &StartSessionRequest,
    agents: &crate::spec_launch::HostCodingAgents,
) -> Result<(), Status> {
    let session_type = req.session_type.trim();
    let launches_tddy_coder = agents
        .agents()
        .session_type(session_type)
        .is_some_and(|declared| declared.launch == LaunchKind::TddyCoder);
    if launches_tddy_coder && !req.display_name.trim().is_empty() {
        return Err(Status::invalid_argument(format!(
            "a {session_type:?} session cannot be named at its start yet: its record is written by \
             its own tddy-coder process; rename it once it runs"
        )));
    }
    Ok(())
}

/// Refuse an orchestrator on a session whose type is declared with the `tddy_coder` launch: its
/// changeset is written by its own `tddy-coder` process, not by this daemon, so the link could not be
/// recorded.
///
/// TODO(start-parity): pass the orchestrator to the spawned `tddy-coder`, which records it the way
/// it records `--stack-parent`.
pub(crate) fn refuse_an_orchestrated_tool_start(
    req: &StartSessionRequest,
    agents: &crate::spec_launch::HostCodingAgents,
) -> Result<(), Status> {
    let session_type = req.session_type.trim();
    let launches_tddy_coder = agents
        .agents()
        .session_type(session_type)
        .is_some_and(|declared| declared.launch == LaunchKind::TddyCoder);
    if launches_tddy_coder && !req.orchestrator_session_id.trim().is_empty() {
        return Err(Status::failed_precondition(format!(
            "a {session_type:?} session cannot be started with an orchestrator yet: its changeset \
             is written by its own tddy-coder process, which does not record one"
        )));
    }
    Ok(())
}

/// Refuse a `tddy_coder` start whose `tool_path` is not one of the daemon's `allowed_tools`, an
/// empty one included: the path is executed, so only a binary the operator listed may be, and an
/// empty one names nothing (it would resolve to the daemon's own working directory). There is no
/// default tool: the caller picks one of the listed paths.
pub(crate) fn refuse_a_tool_path_the_daemon_does_not_allow(
    req: &StartSessionRequest,
    config: &tddy_daemon_kernel::config::DaemonConfig,
) -> Result<(), Status> {
    let tool_path = req.tool_path.trim();
    let allowed: Vec<&str> = config
        .allowed_tools()
        .iter()
        .map(|tool| tool.path.as_str())
        .collect();
    if !tool_path.is_empty() && allowed.contains(&tool_path) {
        return Ok(());
    }
    let refused = if tool_path.is_empty() {
        format!(
            "tool_path is required for a {:?} session",
            req.session_type.trim()
        )
    } else {
        format!("tool_path {tool_path:?} is not in allowed_tools")
    };
    Err(Status::invalid_argument(format!(
        "{refused}; this daemon's allowed_tools are [{}]",
        allowed
            .iter()
            .map(|path| format!("{path:?}"))
            .collect::<Vec<_>>()
            .join(", ")
    )))
}

use tddy_daemon_kernel::daemon_identity::local_instance_id_for_config;

impl LaunchSessions {
    /// The refusals a start the caller is about to begin meets before it creates anything: a session
    /// type this host does not declare, a `tddy_coder` start whose `tool_path` is not allowed, a CLI
    /// session without a model, a `tddy_coder` session with an orchestrator, and a requested branch another
    /// session owns (`Some`, naming the owner). The start core makes the same checks once its task
    /// has named itself, which is too late for the caller to be told by refusal, so a caller that
    /// answers with a handle asks these first (`#start-parity` 4/9).
    pub async fn refuse_a_start_before_it_begins(
        &self,
        req: &StartSessionRequest,
        os_user: &str,
    ) -> Result<Option<BranchConflict>, Status> {
        let launch = crate::harness_from_spec::requested_session_launch(
            &self.coding_agents,
            &req.session_type,
        )?;
        if launch == crate::harness_from_spec::SessionLaunch::TddyCoder {
            refuse_a_tool_path_the_daemon_does_not_allow(req, &self.config)?;
        }
        refuse_a_cli_start_without_a_model(req, Some(&*self.coding_agents))?;
        refuse_an_effort_the_agent_cannot_take(req, Some(&*self.coding_agents))?;
        refuse_an_orchestrated_tool_start(req, &self.coding_agents)?;
        self.owned_branch_conflict(os_user, req).await
    }

    /// Signal the task `task_id` this host runs, as a `CancelTask` does; whether it is registered
    /// here (`#start-parity` 4/9).
    pub async fn cancel_local_task(&self, task_id: &str) -> bool {
        self.task_registry
            .cancel_task(&tddy_task_api::api::TaskId(task_id.to_string()))
            .await
    }

    pub(super) fn eligible_daemon_ids(&self) -> (String, Vec<String>) {
        let local_id = local_instance_id_for_config(&self.config);
        let eligible_rows = self
            .peer_routing
            .eligible_daemon_source()
            .list_eligible_daemons();
        let eligible_ids: Vec<String> = eligible_rows
            .iter()
            .map(|e| e.instance_id.0.clone())
            .collect();
        (local_id, eligible_ids)
    }

    pub(super) async fn forward_start_session(
        &self,
        req: &StartSessionRequest,
        peer_instance_id: String,
    ) -> Result<StartSessionResponse, Status> {
        log::info!(
            "StartSession: forwarding RPC to remote daemon_instance_id={}",
            peer_instance_id
        );
        let slot = self.peer_routing.common_room_livekit_room().ok_or_else(|| {
                Status::failed_precondition(
                    "cannot forward StartSession: this process has no LiveKit common-room connection (configure livekit.common_room with url, api_key, api_secret)",
                )
            })?;
        // Relayed into a discarding sink: the unary caller has no stream to report into, and the
        // forward is bounded by the peer's keep-alives and the relay's idle timeout, not a deadline.
        let discarded = AttachmentProgressSink::discarding();
        let inner = tddy_daemon_kernel::peer_calls::forward_start_session_relaying(
            slot,
            &peer_instance_id,
            req,
            &|event| discarded.relay(event),
        )
        .await
        .map_err(tddy_daemon_kernel::peer_calls::ForwardedStartFailure::into_status)?;
        log::info!(
            "StartSession: forward succeeded session_id={} livekit_server_identity={}",
            inner.session_id,
            inner.livekit_server_identity
        );
        Ok(inner)
    }

    /// Forward a start to a peer, naming the GitHub source this host's own row of the project gives
    /// it: the peer may hold no (or a stale) copy of the project. No row here: nothing to name.
    pub(super) async fn forward_start_naming_local_source(
        &self,
        req: &StartSessionRequest,
        os_user: &str,
        peer_instance_id: String,
    ) -> Result<StartSessionResponse, Status> {
        let local_row = service_util::find_registered_project(
            &tddy_projects::project_storage::FileProjectStore::new(self.fs.clone()),
            &tddy_daemon_kernel::user_paths::OsUserDirs,
            &self.tddy_data_dir,
            os_user,
            req.project_id.trim(),
        )
        .ok()
        .map(|(_, project)| project);
        let forwarded = forwarded_start_request(req, local_row.as_ref());
        self.forward_start_session(&forwarded, peer_instance_id)
            .await
    }

    pub(super) async fn provision_project_for_start(
        &self,
        req: &StartSessionRequest,
        os_user: &str,
        progress: &AttachmentProgressSink,
        cancel: &tokio_util::sync::CancellationToken,
    ) -> Result<(), Status> {
        let project_id = req.project_id.trim();
        if !project_id.is_empty() {
            let projects_dir = projects_path_for_user(os_user, Some(&self.tddy_data_dir))
                .ok_or_else(|| Status::internal("could not resolve projects path"))?;
            // A clone can wait on the operator's passphrase far longer than a forwarded stream
            // tolerates silence, so the stream is kept alive for as long as this waits.
            with_keepalive(
                progress,
                START_KEEPALIVE_INTERVAL,
                self.ensure_project_available_for_start(
                    os_user,
                    &projects_dir,
                    project_id,
                    &req.session_token,
                    req.agent_clone.as_ref(),
                    StartHandles { progress, cancel },
                ),
            )
            .await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod managed_workflow_tests {
    use pretty_assertions::assert_eq;
    use tddy_rpc::Code;

    use super::*;

    fn a_managed_start() -> StartSessionRequest {
        StartSessionRequest {
            managed_codebase: true,
            ..Default::default()
        }
    }

    fn the_builtin(id: &str) -> CodingAgentSpec {
        tddy_coding_agent_specs::embedded_spec(id).expect("the spec is built in")
    }

    #[test]
    fn a_managed_start_of_an_agent_declaring_managed_workflow_is_admitted() {
        // When
        let admitted = (
            refuse_an_unsupported_cli_session_start(
                &the_builtin("claude"),
                "claude-cli",
                &a_managed_start(),
            )
            .map_err(|status| status.message),
            refuse_an_unsupported_cli_session_start(
                &the_builtin("cursor"),
                "cursor-cli",
                &a_managed_start(),
            )
            .map_err(|status| status.message),
        );

        // Then
        assert_eq!(admitted, (Ok(()), Ok(())));
    }

    #[test]
    fn a_managed_start_of_an_agent_without_managed_workflow_is_refused_naming_the_agent() {
        // When
        let refused = refuse_an_unsupported_cli_session_start(
            &the_builtin("opencode"),
            "opencode-cli",
            &a_managed_start(),
        )
        .map_err(|status| (status.code, status.message));

        // Then
        assert_eq!(
            refused,
            Err((
                Code::InvalidArgument,
                "managed_codebase is not supported for opencode-cli sessions: opencode declares no \
                 managed_workflow"
                    .to_string()
            ))
        );
    }

    #[test]
    fn an_unmanaged_start_of_any_agent_is_admitted() {
        // When
        let admitted = refuse_an_unsupported_cli_session_start(
            &the_builtin("opencode"),
            "opencode-cli",
            &StartSessionRequest::default(),
        )
        .map_err(|status| status.message);

        // Then
        assert_eq!(admitted, Ok(()));
    }
}
