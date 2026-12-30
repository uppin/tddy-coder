//! A coding agent (Claude Code, Codex, OpenCode over ACP) as a roster entry: how its catalog row
//! becomes a record, how a managed session admits it, and how its conversation is opened.
//!
//! The session itself, the catalog and the confinement table live in `tddy-coding-subagent`; this
//! module is the daemon-side glue that reads the session, the config and the launcher port.
//!
//! Feature: docs/ft/daemon/session-agent-roster.md § Coding agents

use std::path::{Path, PathBuf};

use tddy_agent_backend_api::api::acp::{OpenSession, UsageTapSpec};
use tddy_agent_backend_api::api::conversation_drivers::{AcpOpenError, AcpOpening};
use tddy_changeset_api::api::session_agent::{
    AgentIdError, AgentKindRecord, AgentPlacementRecord, SessionAgentRecord,
};
use tddy_changeset_api::api::session_metadata::SessionMetadata;
use tddy_coding_subagent::{
    refuse_unless_registry_confinable, transport_of_spec, AgentTransport, CodingAgentDef,
    CodingAgentLaunch, CodingAgentSession, LaunchedAgent, Transport,
};
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_rpc::Status;
use tddy_service_interface::proto::types::AgentKind;
use tddy_subagent_worktree_api::api::conversation_id::ConversationId;

use crate::agent_host_callbacks::{AgentRoster, CodingAgentStarter};
use crate::agent_roster::qualified_agent_id;
use crate::seed_codebase::read_session_metadata;
use crate::usage_registration::{accounted_binding, register_usage_conversation};

/// The coding agents this daemon offers: harness profiles under `<tddyhome>/agents` on an agent
/// `coding_agents` declares with a transport, then its `allowed_agents` ids `coding_agents` declares
/// ACP agents (`tddy_coding_subagent::coding_agent_defs_from`).
pub fn coding_agent_defs_for(
    fs: &dyn tddy_fs_contract::Fs,
    tddy_data_dir: &Path,
    config: &DaemonConfig,
    coding_agents: &tddy_coding_agent_specs::CodingAgentRegistry,
) -> Vec<CodingAgentDef> {
    let allowed: Vec<(String, Option<String>)> = config
        .allowed_agents()
        .iter()
        .map(|agent| (agent.id.clone(), agent.label.clone()))
        .collect();
    coding_agent_defs_from(fs, coding_agents, &tddy_data_dir.join("agents"), &allowed)
}

/// The roster entry attaching `def` produces. A coding agent replaces no tool and carries no tool
/// list: its own tools are its harness's.
pub fn coding_agent_record(
    def: &CodingAgentDef,
    daemon_instance_id: &str,
) -> Result<SessionAgentRecord, AgentIdError> {
    Ok(SessionAgentRecord {
        agent_id: qualified_agent_id(&def.name, daemon_instance_id)?,
        name: def.name.clone(),
        daemon_instance_id: daemon_instance_id.to_string(),
        label: def.label.clone().filter(|s| !s.trim().is_empty()),
        model: def.model.clone(),
        replaces: Vec::new(),
        tools: Vec::new(),
        codebase_session_id: None,
        kind: AgentKindRecord::CodingAgent,
        harness: Some(def.harness.clone()),
        placement: Default::default(),
    })
}

/// The wire spelling of a record's kind.
#[must_use]
pub fn agent_kind_to_wire(kind: AgentKindRecord) -> AgentKind {
    match kind {
        AgentKindRecord::Model => AgentKind::Model,
        AgentKindRecord::CodingAgent => AgentKind::CodingAgent,
    }
}

/// The persisted kind a wire `kind` stands for. A number this daemon does not know is refused
/// naming it — read as a model, a peer's newer kind would be attached as something it is not.
pub fn agent_kind_from_wire(kind: i32) -> Result<AgentKindRecord, Status> {
    match AgentKind::try_from(kind) {
        Ok(AgentKind::Model) => Ok(AgentKindRecord::Model),
        Ok(AgentKind::CodingAgent) => Ok(AgentKindRecord::CodingAgent),
        Err(_) => Err(Status::invalid_argument(format!(
            "agent kind {kind} is not one this daemon knows (model = {}, coding agent = {})",
            AgentKind::Model as i32,
            AgentKind::CodingAgent as i32
        ))),
    }
}

/// Refuse a coding agent whose harness cannot have its native tools withdrawn, for a managed
/// session — whose main agent has none, so its subagent must not either. Never launched
/// unconfined. `managed` is the session's `managed_codebase`, as its caller already read it; what
/// the agent can withdraw is its spec's in `coding_agents`
/// (`tddy_coding_subagent::refuse_unless_registry_confinable`).
pub fn refuse_unconfinable_harness(
    session_id: &str,
    record: &SessionAgentRecord,
    managed: bool,
    coding_agents: &tddy_coding_agent_specs::CodingAgentRegistry,
) -> Result<(), Status> {
    match record.kind {
        AgentKindRecord::CodingAgent => refuse_in_managed_session(
            session_id,
            &record.agent_id,
            record.harness.as_deref().unwrap_or_default(),
            managed,
            coding_agents,
        ),
        AgentKindRecord::Model => Ok(()),
    }
}

fn refuse_in_managed_session(
    session_id: &str,
    agent_id: &str,
    harness: &str,
    managed: bool,
    coding_agents: &tddy_coding_agent_specs::CodingAgentRegistry,
) -> Result<(), Status> {
    refuse_unless_registry_confinable(coding_agents, harness, managed).map_err(|reason| {
        Status::failed_precondition(format!(
            "coding agent '{agent_id}' cannot join session '{session_id}', a managed codebase: \
             {reason}"
        ))
    })
}

/// Refuse a `system_prompt` for a coding agent, which keeps its own.
fn refuse_system_prompt(
    record: &SessionAgentRecord,
    system_prompt: Option<&str>,
) -> Result<(), Status> {
    match system_prompt {
        Some(_) => Err(Status::invalid_argument(format!(
            "coding agent '{}' keeps its own system prompt; `system_prompt` is not supported \
             for a coding agent",
            record.agent_id
        ))),
        None => Ok(()),
    }
}

/// The worktree a coding agent of `session_id` works on: the session's own checkout.
pub(crate) fn session_worktree(
    session_id: &str,
    agent_id: &str,
    metadata: &SessionMetadata,
) -> Result<PathBuf, Status> {
    metadata
        .repo_path
        .as_deref()
        .map(PathBuf::from)
        .ok_or_else(|| {
            Status::failed_precondition(format!(
                "session '{session_id}' has no worktree for coding agent '{agent_id}' to work on"
            ))
        })
}

/// Start the coding agent `launch` names through `starter` and open its conversation: a headless
/// conversation for a headless harness, an ACP session for any other.
pub async fn start_coding_agent_session(
    starter: &CodingAgentStarter,
    launch: &CodingAgentLaunch,
    coding_agents: &tddy_coding_agent_specs::CodingAgentRegistry,
) -> Result<CodingAgentSession, Status> {
    match harness_transport(coding_agents, &launch.def.harness) {
        Some(Transport::Headless) => start_headless_session(starter, launch).await,
        Some(Transport::Acp) | None => start_acp_session(starter, launch, coding_agents).await,
    }
}

/// The transport the host's spec for `harness` declares; `None` for a harness it does not declare.
fn harness_transport(
    coding_agents: &tddy_coding_agent_specs::CodingAgentRegistry,
    harness: &str,
) -> Option<Transport> {
    coding_agents.get(harness).and_then(transport_of_spec)
}

/// Where the conversation's ACP usage updates are tapped, from the spec's `acp.usage_events`:
/// `<session_dir>/usage/<conversation_id>.jsonl`. `None` when the spec declares none, or the launch
/// names no session directory or conversation.
fn acp_usage_tap(
    coding_agents: &tddy_coding_agent_specs::CodingAgentRegistry,
    launch: &CodingAgentLaunch,
) -> Option<UsageTapSpec> {
    let events = coding_agents
        .get(&launch.def.harness)?
        .acp()?
        .usage_events
        .clone();
    // TODO(usage-binding): a `shared`-placement ACP conversation launches with no
    // `conversation_id` (that field names the clone worktree its exec calls run in), so it is
    // registered for usage but never tapped. Recommended: a separate tap-id field on the launch.
    // See docs/dev/todo/2026-11-11-shared-acp-conversation-usage-untapped.md.
    let conversation = launch.conversation_id.as_deref()?;
    let session_dir = launch.session_dir.as_ref()?;
    UsageTapSpec::for_conversation(session_dir, conversation, events)
}

/// A headless conversation: the launcher's CLI command, run once per turn on the def's model.
async fn start_headless_session(
    starter: &CodingAgentStarter,
    launch: &CodingAgentLaunch,
) -> Result<CodingAgentSession, Status> {
    let refused =
        |e: tddy_discovery::subagent::SubagentError| Status::failed_precondition(e.to_string());
    let mut command = starter
        .launcher
        .headless_command_for(launch)
        .await
        .map_err(refused)?;
    // The CLI runs the model the session reports, whatever model the launcher named.
    command.model = Some(launch.def.model.clone());
    Ok(CodingAgentSession::over(
        starter.drivers.headless(command),
        launch.def.model.clone(),
    ))
}

/// An ACP session: the agent's command, its MCP servers, and the session opened over it. The MCP
/// servers are settled first, so a refusal there never leaves a process started as another user.
async fn start_acp_session(
    starter: &CodingAgentStarter,
    launch: &CodingAgentLaunch,
    coding_agents: &tddy_coding_agent_specs::CodingAgentRegistry,
) -> Result<CodingAgentSession, Status> {
    let refused =
        |e: tddy_discovery::subagent::SubagentError| Status::failed_precondition(e.to_string());
    let launcher = &starter.launcher;
    let mcp_servers = launcher.mcp_servers_for(launch).await.map_err(refused)?;
    // A managed session's agent loses its native tools: through `_meta` for the harness that
    // takes them there; the others get theirs through the launcher's environment. Asked before the
    // transport, so a refusal here never leaves a process started.
    let meta = launcher.session_meta_for(launch).await.map_err(refused)?;
    // The agent starts with the hooks its spec's declared adapter prepared; the session runs with,
    // and holds, them.
    let LaunchedAgent { transport, hooks } =
        launcher.launch_agent(launch).await.map_err(refused)?;
    let open = OpenSession {
        cwd: launch.worktree.clone(),
        resume: None,
        model: Some(launch.def.model.clone()),
        mcp_servers,
        meta,
        usage_tap: acp_usage_tap(coding_agents, launch),
    };
    let model = launch.def.model.clone();
    let permissions = std::sync::Arc::new(tddy_coding_subagent::ParkedPermissions::default());
    let opening = AcpOpening {
        session: open,
        permissions: permissions.clone(),
        hooks: &hooks,
    };
    // Which failure the agent's half reads as depends on how the agent is reached.
    let (unreached, opened) = match transport {
        AgentTransport::Command(command) => (
            "could not start the coding agent",
            starter.drivers.open_spawned(command, opening).await,
        ),
        AgentTransport::Stream(stream) => (
            "could not reach the coding agent",
            starter.drivers.open_relayed(stream, opening).await,
        ),
    };
    let conversation = opened.map_err(|e| {
        let reason = match e {
            AcpOpenError::Agent(e) => format!("{unreached}: {e}"),
            AcpOpenError::Session(e) => format!("could not open the coding agent: {e}"),
        };
        refused(tddy_discovery::subagent::SubagentError::from(reason))
    })?;
    Ok(CodingAgentSession::with_conversation(
        conversation,
        permissions,
        model,
        Some(hooks),
    ))
}

impl AgentRoster {
    /// Forget conversation `conversation_id`, which this host has closed: its approval route, and
    /// the files a headless launch wrote for it. An id that is not a plain name names no directory,
    /// so none is removed for it.
    pub fn conversation_closed(&self, conversation_id: &str) {
        if let Some(routes) = self.host.approval_routes() {
            routes.remove(conversation_id);
        }
        if ConversationId::parse(conversation_id).is_err() {
            return;
        }
        if let Err(e) = tddy_coding_subagent::launcher::close_headless_conversation_on(
            &*self.fs,
            &self.tddy_data_dir,
            conversation_id,
        ) {
            log::warn!(
                "could not remove the headless files of conversation {conversation_id}: {e}"
            );
        }
    }

    /// The coding agent this daemon offers under `name`, if any.
    pub(crate) fn coding_agent_def(&self, name: &str) -> Option<CodingAgentDef> {
        coding_agent_defs_for(
            &*self.fs,
            &self.tddy_data_dir,
            &self.config,
            &self.coding_agents,
        )
        .into_iter()
        .find(|def| def.name == name)
    }

    /// The GitHub user `session_token` authenticates.
    pub fn session_github_user(&self, session_token: &str) -> Result<String, Status> {
        (self.user_resolver)(session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))
    }

    /// The OS user `session_token`'s caller runs as on this daemon — what a coding agent runs as.
    fn session_os_user(&self, session_token: &str) -> Result<String, Status> {
        let github_user = self.session_github_user(session_token)?;
        self.config.os_user_for_github(&github_user).ok_or_else(|| {
            Status::permission_denied(format!(
                "GitHub user {github_user} has no users[] entry on this daemon; a coding agent \
                 runs as the session's OS user"
            ))
        })
    }

    /// Everything a launch of `record` for `session_id` needs, read from the caller, the daemon's
    /// offer and the session's metadata — refused when a managed session cannot confine it.
    fn coding_agent_launch(
        &self,
        session_id: &str,
        session_dir: &Path,
        record: &SessionAgentRecord,
        session_token: &str,
    ) -> Result<CodingAgentLaunch, Status> {
        let session_os_user = self.session_os_user(session_token)?;
        let def = self.coding_agent_def(&record.name).ok_or_else(|| {
            Status::invalid_argument(format!(
                "coding agent '{}' resolves to no harness profile or ACP allowed agent on this \
                 daemon any more",
                record.agent_id
            ))
        })?;
        let metadata = read_session_metadata(&*self.fs, session_id, session_dir)?;
        let managed = metadata.managed_codebase;
        refuse_in_managed_session(
            session_id,
            &record.agent_id,
            &def.harness,
            managed,
            &self.coding_agents,
        )?;
        Ok(CodingAgentLaunch {
            worktree: session_worktree(session_id, &record.agent_id, &metadata)?,
            def,
            session_id: session_id.to_string(),
            session_os_user,
            managed,
            session_token: session_token.to_string(),
            conversation_id: None,
            session_dir: Some(session_dir.to_path_buf()),
        })
    }

    /// A conversation with a coding agent, started through the daemon's launcher as the session's
    /// OS user. It works on the session's worktree when the agent is `shared`, and on the
    /// conversation's own worktree — created here, before the agent starts — when it is `clone`.
    /// Without a launcher this refuses naming that — a coding agent is never started some other way.
    pub(crate) async fn open_coding_agent_session(
        &self,
        session_id: &str,
        conversation_id: &str,
        session_dir: &Path,
        record: &SessionAgentRecord,
        session_token: &str,
        system_prompt: Option<&str>,
    ) -> Result<Box<dyn tddy_discovery::subagent::SubagentSession>, Status> {
        refuse_system_prompt(record, system_prompt)?;
        let starter = self.coding_agent_launcher.clone().ok_or_else(|| {
            Status::failed_precondition(format!(
                "coding agent '{}' cannot start: this daemon has no coding-agent launcher \
                 configured",
                record.agent_id
            ))
        })?;
        let mut launch =
            self.coding_agent_launch(session_id, session_dir, record, session_token)?;
        // Checked before anything is created or started: a refused open leaves nothing behind.
        let accounted = accounted_binding(
            &*self.fs,
            &self.coding_agents,
            session_dir,
            &launch.def.harness,
            self.usage.as_ref(),
        )?;
        let clone = match record.placement {
            AgentPlacementRecord::Shared => None,
            AgentPlacementRecord::Clone => {
                let git = (self.git)().map_err(|e| Status::internal(e.to_string()))?;
                let worktree = crate::clone_placement::open_conversation_worktree(
                    self.conversation_worktree_source()?,
                    &git,
                    self.fs.clone(),
                    &launch.worktree,
                    session_id,
                    conversation_id,
                )
                .await?;
                launch.worktree = worktree.root().to_path_buf();
                // Its exec calls run in the same worktree: the launch names the conversation, and
                // the tool server hands that name to `tddy-tools` (see `CONVERSATION_ID_ENV`).
                launch.conversation_id = Some(conversation_id.to_string());
                Some(worktree)
            }
        };
        let session = start_coding_agent_session(&starter, &launch, &self.coding_agents).await?;
        let session = match accounted.and_then(|binding| {
            register_usage_conversation(
                &self.fs,
                binding,
                session_dir,
                &launch,
                tddy_daemon_kernel_privilege::home_dir_for_user(&launch.session_os_user),
                &record.name,
                conversation_id,
            )
        }) {
            Some(reading) => session.with_usage_reading(reading),
            None => session,
        };
        // A headless conversation's permission requests park on its session, so the approvals for it
        // are answered from there.
        if harness_transport(&self.coding_agents, &launch.def.harness) == Some(Transport::Headless)
        {
            if let Some(routes) = self.host.approval_routes() {
                routes.register_permissions(conversation_id, session.permissions());
            }
        }
        let turns: Box<dyn tddy_discovery::subagent::SubagentSession> = match clone {
            None => Box::new(session),
            Some(worktree) => Box::new(crate::clone_placement::CodingAgentConversationTurns::new(
                Box::new(session),
                worktree,
            )),
        };
        Ok(turns)
    }
}

/// `coding_agent_defs_from` over the harness profiles in `agents_dir` (`<tddyhome>/agents`) — what
/// a daemon resolves a listing, an attach and an open against, so the three read one list. Moved
/// here from `tddy-coding-subagent` in #flat-t4 18: reading the profiles directory is the
/// discovery implementation's, which this wiring crate already depends on.
pub fn coding_agent_defs_from(
    fs: &dyn tddy_fs_contract::Fs,
    registry: &tddy_coding_agent_specs::CodingAgentRegistry,
    agents_dir: &Path,
    allowed_agent_ids: &[(String, Option<String>)],
) -> Vec<CodingAgentDef> {
    let profiles = tddy_discovery::harness_profile::load_harness_profiles_on(fs, agents_dir);
    tddy_coding_subagent::coding_agent_defs_from(registry, &profiles, allowed_agent_ids)
}
