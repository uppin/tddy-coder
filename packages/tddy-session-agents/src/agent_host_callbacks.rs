//! What the agent topic needs from the session host that is not one of its fields, and the owned
//! handle that carries both.
//!
//! The agent roster, its clones and agent-def resolution read a fixed set of host fields
//! ([`tddy_session_agents::AgentRosterState`] lends them for one call). Five capabilities are not
//! fields, and all of them live in wiring above this topic: [`AgentHostCallbacks`] is how the
//! topic reaches them without naming the host. [`AgentRoster`] is the same fields **owned**, plus
//! those callbacks, for the places a borrow cannot go: a `tokio::spawn`, a `'static` closure, a
//! guard that outlives the call.
//!
//! Its fields carry the host's names, so a method that moves from `impl DaemonSessionHost` to
//! `impl AgentRoster` changes its `impl` header and nothing in the body, and the `self.clone()` it
//! hands to a task is textually the same.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tddy_coding_subagent_api::api::approvals::ApprovalRouting;
use tddy_coding_subagent_api::api::headless::HeadlessConversationFiles;
use tddy_coding_subagent_api::api::launcher::CodingAgentLauncher;
use tddy_coding_subagent_api::api::sessions::CodingAgentSessions;
use tddy_discovery_api::api::subagent::ModelLoops;
use tddy_git_exec_contract::GitResolver;

use crate::seed_codebase;
use crate::seed_codebase::SeededAgentClones;
use crate::seeded_clone_guard;
use crate::session_agent_clone::{HostedAgentClones, HostedClone, SessionAgentCloneStore};
use crate::session_agent_roster::SessionAgentRosterStore;
use crate::AgentRosterState;
use tddy_daemon_extensions::{
    OpenedRoom, RoomAdmission, RoomBroadcast, RoomDirectory, RoomTokenMinter, SessionRooms,
    WorktreeSnapshot,
};
use tddy_daemon_kernel_api::api::{SessionUserResolver, UserDirs};
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_host_service_api::api::peer_routing::PeerRouting;
use tddy_model_registry_api::api::assistants::RegistryAssistants;
/// The port a room is joined through and the null object for a build with no transport: the types
/// of [`AgentRoster::room_connector`], named here so the session host that fills it does not need
/// a dependency of its own on the room client.
pub use tddy_room_client::{NoRoomTransport, RoomConnector};
use tddy_rpc::Status;
use tddy_service_interface::proto::exec_tools::ExecuteToolRequest;
use tddy_service_interface::proto::exec_tools::ExecuteToolResponse;
use tddy_session_sync_api::api::mirrors::SessionMirrors;
use tddy_subagent_worktree_api::api::conversation_worktrees::ConversationWorktreeSource;

/// The capabilities of the session host the agent topic calls and does not own.
///
/// Implemented once, on the host, in wiring (`svc_agent_host_ports`).
#[async_trait::async_trait]
pub trait AgentHostCallbacks: Send + Sync {
    /// Measure a checkout that lives on a peer: the same answer a caller's own
    /// `GetWorktreeSnapshot` gets, peer routing and blocking-pool budget included.
    async fn worktree_snapshot(
        &self,
        session_token: &str,
        codebase_session_id: &str,
        codebase_instance_id: &str,
    ) -> Result<WorktreeSnapshot, Status>;

    /// Run one exec tool on this daemon, through its task registry and jails (see
    /// `LocalExecTools::run_exec_tool_locally`).
    async fn run_exec_tool_locally(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &Path,
        worktree_root: &Path,
        os_user: &str,
    ) -> ExecuteToolResponse;

    /// The clone this daemon hosts for `session_id`, when it holds one (see
    /// `LocalExecTools::hosted_clone_for`).
    fn hosted_clone_for(&self, session_id: &str) -> Option<Arc<HostedClone>>;

    /// The routes a headless conversation's permission approvals are answered through, when this
    /// host has them. `None` refuses every approval, so a host that wires none is never granting one.
    fn approval_routes(&self) -> Option<Arc<dyn ApprovalRouting>> {
        None
    }

    /// Serve one exec tool for a session whose checkout this daemon holds as an agent clone: the
    /// read/write split (see `LocalExecTools::run_hosted_clone_tool`).
    async fn run_hosted_clone_tool(
        &self,
        req: &ExecuteToolRequest,
        clone: &HostedClone,
    ) -> ExecuteToolResponse;

    /// Open the session's room over a checkout this daemon holds, unless it is open already (the
    /// host's `ensure_session_room`: the integration behind the host's reach port opens it).
    /// `Ok(None)` means this daemon has no room integration configured and hosts no rooms.
    async fn ensure_session_room(
        &self,
        session_id: &str,
        session_dir: &Path,
        worktree_root: &Path,
    ) -> Result<Option<OpenedRoom>, Status>;
}

/// What starts a coding agent and opens its conversation: the daemon's launcher, which names how
/// the agent runs, the sessions opened over it, and the files a headless one leaves, which its close
/// removes. None can be wired without the others.
#[derive(Clone)]
pub struct CodingAgentStarter {
    pub launcher: Arc<dyn CodingAgentLauncher>,
    pub sessions: Arc<dyn CodingAgentSessions>,
    pub headless_files: Arc<dyn HeadlessConversationFiles>,
}

/// The session host's roster fields, owned, plus its callbacks.
///
/// Built per call by the host (`DaemonSessionHost::agent_roster`). Every shared field is the `Arc`
/// the host holds, so a clone of this talks to the stores, rooms and peers the host does.
#[derive(Clone)]
pub struct AgentRoster {
    /// This host's project registry.
    pub projects: Arc<dyn tddy_projects_api::api::ProjectStore>,
    /// The `tddy-remote-git-repo` binary, as the wiring resolved it.
    pub remote_git_repo_path: String,
    pub config: DaemonConfig,
    pub tddy_data_dir: std::path::PathBuf,
    /// Where a user's sessions and projects live, resolved by the composition root.
    pub user_dirs: Arc<dyn UserDirs>,
    pub user_resolver: SessionUserResolver,
    pub peer_routing: PeerRouting,
    pub room_directory: Arc<dyn RoomDirectory>,
    pub session_rooms: Arc<dyn SessionRooms>,
    pub room_broadcast: Arc<dyn RoomBroadcast>,
    pub room_tokens: Arc<dyn RoomTokenMinter>,
    pub room_connector: Arc<dyn RoomConnector>,
    pub session_agent_rosters: Arc<SessionAgentRosterStore>,
    pub session_agent_clones: Arc<SessionAgentCloneStore>,
    pub hosted_agent_clones: Arc<HostedAgentClones>,
    pub roster_keepalive_interval: Duration,
    pub session_admissions: Arc<dyn RoomAdmission>,
    pub model_registry: Option<Arc<dyn RegistryAssistants>>,
    /// What starts a coding agent for a conversation. `None` on a daemon with no launcher wired —
    /// a coding-agent conversation is then refused naming that, never started some other way.
    pub coding_agent_launcher: Option<CodingAgentStarter>,
    /// What evaluates a conversation's usage binding. `None` on a daemon with no accounting wired —
    /// opening a conversation the session would account is then refused naming that.
    pub usage: Option<Arc<dyn tddy_usage_api::api::UsageAccounting>>,
    /// The coding agents this host declares (`#agent-tools 27/28`): what its catalog offers and what
    /// a managed session's confinement reads, never the agents' names.
    pub coding_agents: Arc<dyn tddy_coding_agent_specs_api::api::CodingAgents>,
    /// The host's capabilities that are not fields.
    pub host: Arc<dyn AgentHostCallbacks>,
    /// The git a clone's checkout, mirror and conversation worktrees run.
    pub git: GitResolver,
    /// Where session, project and agent-def files are read and written.
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
    /// What gives a clone-placed conversation a worktree of its own, installed by the composition
    /// root. `None` refuses such an open.
    pub conversation_worktrees: Option<Arc<dyn ConversationWorktreeSource>>,
    /// What keeps a hosted clone equal to its session, installed by the composition root. `None`
    /// refuses to hold a clone.
    pub session_mirrors: Option<Arc<dyn SessionMirrors>>,
    /// What runs a model agent's conversation, installed by the composition root. `None` refuses
    /// such an open.
    pub model_loops: Option<Arc<dyn ModelLoops>>,
}

impl AgentRoster {
    /// The installed model loops. A host with none is refused: it must not answer as if the agent
    /// had ended.
    pub(crate) fn model_loops(&self) -> Result<&dyn ModelLoops, Status> {
        self.model_loops.as_deref().ok_or_else(|| {
            Status::failed_precondition(
                "this host has no model loops installed, so a conversation with a model agent \
                 cannot be opened",
            )
        })
    }

    /// The installed conversation worktree source. A host with none is refused: a clone-placed
    /// conversation never works on the session worktree instead.
    pub(crate) fn conversation_worktree_source(
        &self,
    ) -> Result<&dyn ConversationWorktreeSource, Status> {
        self.conversation_worktrees.as_deref().ok_or_else(|| {
            Status::failed_precondition(
                "this host has no conversation worktree source installed, so a clone-placed \
                 agent's conversation cannot be opened",
            )
        })
    }

    /// The fields as the borrowed view the functions in `tddy-session-agents` take.
    pub(crate) fn state(&self) -> AgentRosterState<'_> {
        AgentRosterState {
            fs: &self.fs,
            projects: &self.projects,
            remote_git_repo_path: &self.remote_git_repo_path,
            config: &self.config,
            tddy_data_dir: &self.tddy_data_dir,
            user_resolver: &self.user_resolver,
            peer_routing: &self.peer_routing,
            room_directory: &self.room_directory,
            session_rooms: &self.session_rooms,
            room_broadcast: &self.room_broadcast,
            room_tokens: &self.room_tokens,
            room_connector: &self.room_connector,
            session_agent_rosters: &self.session_agent_rosters,
            session_agent_clones: &self.session_agent_clones,
            hosted_agent_clones: &self.hosted_agent_clones,
            roster_keepalive_interval: self.roster_keepalive_interval,
            session_admissions: &self.session_admissions,
            model_registry: &self.model_registry,
            session_mirrors: &self.session_mirrors,
        }
    }
}

/// The daemon in its capacity as the claimant of the clones a session's peer-owned agents read.
///
/// A shallow clone of the service (every mutable field is behind an `Arc`) rather than the service
/// itself, so the free spawn functions can be handed the one collaborator they need without naming
/// the concrete daemon type in their signatures.
pub struct DaemonSeedCloneClaimant {
    pub service: AgentRoster,
}

#[async_trait::async_trait]
impl SeededAgentClones for DaemonSeedCloneClaimant {
    async fn claim_for_seed(
        &self,
        session_id: &str,
        codebase: &seed_codebase::SeedCodebase,
        session_token: &str,
        records: &mut [tddy_changeset_api::api::session_agent::SessionAgentRecord],
    ) -> Result<seeded_clone_guard::SeededCloneGuard, Status> {
        self.service
            .claim_co_located_seed_clones(session_id, codebase, session_token, records)
            .await
    }
}
