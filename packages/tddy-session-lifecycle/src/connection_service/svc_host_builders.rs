use super::agent_host_callbacks::CodingAgentStarter;
use super::svc_host_groups::{HostInstalls, HostPorts, HostRegistries};
use super::DaemonSessionHost;

use std::time::Duration;

use tddy_host_service_api::api::multi_host::EligibleDaemonSource;
use tddy_host_service_api::api::peer_routing::PeerRouting;
use tddy_session_lifecycle_contract::HostAssembly;
use tddy_spawn::spawn_worker;
use tddy_task_api::api::Tasks;

use crate::{connection_service::ROSTER_KEEPALIVE_INTERVAL, CliSessionManager};
use tddy_daemon_extensions::SessionRooms;
use tddy_worktree_service_api::api::host_worktrees::{HostWorktrees, ProjectWorktreeSizes};
use tddy_worktree_service_api::api::worktree_files::WorktreeFiles;
use tddy_worktree_service_rules::removal::no_worktree_operations;

use std::sync::Arc;

use tddy_daemon_kernel::operator_channel::SharedOperatorChannel;

use std::path::PathBuf;

use crate::config::DaemonConfig;
use crate::connection_service::svc_host_builders::stores::build_host_stores;
use crate::connection_service::svc_host_builders::stores::default_agent_tool_sockets;
use crate::connection_service::svc_host_builders::stores::default_session_agent_rosters;
use crate::connection_service::svc_host_builders::stores::HostStores;
use crate::connection_service::svc_host_builders::stores::NoHostGithubCli;
use crate::connection_service::svc_host_builders::stores::NoWorkspaceSandboxProvisioner;

/// Directory name the staging base takes under the process temp dir.
const STAGING_BASE_DIR_NAME: &str = "tddy-staging";

/// The staging base a daemon uses unless one is injected: `{temp_dir}/tddy-staging/`. A staged
/// batch is only useful between its upload and the `StartSession` that consumes it, and nothing
/// deletes a consumed or abandoned batch — so the root lives where the host clears it on restart,
/// which bounds abandonment without a TTL, a GC job or any new failure mode.
#[must_use]
fn default_staging_base_dir() -> PathBuf {
    std::env::temp_dir().join(STAGING_BASE_DIR_NAME)
}

impl DaemonSessionHost {
    /// A session host over `coding_agents`: the daemon's one coding-agent registry, loaded once at
    /// start and shared with every other consumer (Telegram, the reserved-ids step, the model
    /// probe). A host that legitimately has none is given an empty one
    /// (`tddy_agent_launch::host_coding_agents::no_coding_agents`), whose every agent start is
    /// refused `FAILED_PRECONDITION`.
    ///
    /// `assembly` is the effects the program chooses once: the sandbox's, the git and the framing.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
        config: DaemonConfig,
        sessions_base_for_user: tddy_daemon_kernel::SessionsBaseResolver,
        tddy_data_dir: PathBuf,
        user_resolver: tddy_daemon_kernel::SessionUserResolver,
        spawn_client: Option<(spawn_worker::SpawnClient, i32)>,
        spawn_backend: tddy_spawn::supervisor_client::SpawnBackendChoice,
        peer_routing: PeerRouting,
        operator_channel: SharedOperatorChannel,
        cli_manager: Arc<CliSessionManager>,
        coding_agents: Arc<tddy_agent_launch::spec_launch::HostCodingAgents>,
        assembly: HostAssembly,
    ) -> Self {
        // Taken apart without `..`, so a port added to the assembly does not compile unused.
        let HostAssembly {
            sandbox: sandbox_ports,
            git,
            framing,
            ptys,
        } = assembly;
        cli_manager.set_pty_spawner(ptys);
        let spawn_client = spawn_client.map(|(c, _pid)| Arc::new(c));
        let HostStores {
            host_session_sockets,
            session_agent_clones,
        } = build_host_stores(std::sync::Arc::clone(&fs), &framing);
        let user_runner =
            std::sync::Arc::new(tddy_spawn::brokered_user_runner::BackendUserRunner::new(
                spawn_backend.clone(),
                std::sync::Arc::clone(&fs),
            ));
        tddy_cli_sessions::tmux::set_user_runner(user_runner);
        // The manager's registry: its terminals and this host's tasks are listed in one place.
        let task_registry = cli_manager.tasks();
        Self {
            config,
            sessions_base_for_user,
            tddy_data_dir,
            user_resolver,
            spawn_client,
            spawn_backend,
            peer_routing,
            operator_channel,
            cli_manager,
            sandbox_manager: Arc::new(
                tddy_daemon_sandbox::sandbox_session::SandboxSessionManager::new(),
            ),
            workspace_sandboxes: Arc::new(
                tddy_daemon_sandbox::workspace_tool_sandbox::WorkspaceSandboxRegistry::new(),
            ),
            // None until the program installs one (`with_workspace_sandbox_provisioner`).
            workspace_sandbox_provisioner: Arc::new(NoWorkspaceSandboxProvisioner),
            sandbox_ports,
            git,
            task_registry,
            roster_keepalive_interval: ROSTER_KEEPALIVE_INTERVAL,
            host_session_sockets,
            // A server daemon's placement; `runtime::build` replaces it on an embedded host
            // (`with_agent_tool_sockets`).
            agent_tool_sockets: default_agent_tool_sockets(std::sync::Arc::clone(&fs), &framing),
            framing,
            // None until the program installs one (`with_worktree_size_calculator`).
            worktree_size_calculator: None,
            // None until the program installs one (`with_github_cli`).
            github_cli: Arc::new(NoHostGithubCli),
            staging_base_dir: default_staging_base_dir(),
            session_agent_rosters: default_session_agent_rosters(
                &session_agent_clones,
                &coding_agents,
                std::sync::Arc::clone(&fs),
            ),
            session_agent_clones,
            coding_agents,
            ports: HostPorts::unwired(),
            installs: HostInstalls::default(),
            registries: HostRegistries::new(std::sync::Arc::clone(&fs)),
            fs,
        }
    }

    /// Install the handle each jail's family-B relay is built from, once this service lives behind
    /// an `Arc` (see `runtime::build`).
    ///
    /// Only a [`std::sync::Weak`] is kept, never an `Arc`: it is stored in a field of the host, so a
    /// strong reference would be a cycle that keeps the daemon — and therefore every jail in its
    /// `WorkspaceSandboxRegistry` — alive forever.
    pub fn install_sandbox_rpc_bridge(self: &Arc<Self>) {
        let _ = self.registries.sandbox_rpc_bridge.set(Arc::downgrade(self));
    }

    /// The host-side dispatch the jail built for `session_id` relays family B to, bound to that
    /// session: `session_dir` is the session's directory under its owner's sessions base, as the
    /// daemon resolved it to build the jail.
    pub fn sandbox_rpc_handler(
        &self,
        session_id: &str,
        session_dir: &std::path::Path,
    ) -> Arc<dyn tddy_sandbox_runner_api::api::HostRpcHandler> {
        let conn = self.registries.sandbox_rpc_bridge.get().cloned().expect(
            "sandbox RPC bridge not installed — runtime must call install_sandbox_rpc_bridge",
        );
        Arc::new(
            crate::connection_service::daemon_rpc_handler::DaemonRpcHandler {
                conn,
                bound: super::daemon_rpc_handler::BoundJailSession {
                    session_id: session_id.to_string(),
                    session_dir: session_dir.to_path_buf(),
                },
            },
        )
    }

    /// Install the worktree size calculator this host reads (builder). The daemon passes the one its
    /// worktree service streams from, so the Worktrees screen and the project-home worktree tools
    /// share one calculation state.
    #[must_use]
    pub fn with_worktree_size_calculator(
        mut self,
        calculator: Arc<dyn ProjectWorktreeSizes>,
    ) -> Self {
        self.debug_assert_rpc_families_not_installed("with_worktree_size_calculator");
        self.worktree_size_calculator = Some(calculator);
        self
    }

    /// The worktree size calculator this host reads, shared rather than copied, so a handler that
    /// lists worktrees agrees with the Worktrees screen on what is being calculated. `None` on a
    /// host given none, whose worktree listings are refused.
    #[must_use]
    pub fn worktree_size_calculator(&self) -> Option<Arc<dyn ProjectWorktreeSizes>> {
        self.worktree_size_calculator.clone()
    }

    /// Install what starts git and drives a target on behalf of a session's worktree (builder).
    /// A host given none refuses the work that needs it, by name.
    #[must_use]
    pub fn with_host_worktrees(mut self, worktrees: Arc<dyn HostWorktrees>) -> Self {
        self.debug_assert_rpc_families_not_installed("with_host_worktrees");
        self.installs.host_worktrees = Some(worktrees);
        self
    }

    /// The worktree operations this host was given, for the RPC handlers built over it.
    #[must_use]
    pub fn installed_worktrees(&self) -> Option<Arc<dyn HostWorktrees>> {
        self.installs.host_worktrees.clone()
    }

    /// Install the git sessions' worktrees are cut, read and pushed with (builder). A host given
    /// none refuses the work that needs it, by name.
    #[must_use]
    pub fn with_host_git(mut self, host_git: Arc<dyn tddy_git_api::api::HostGit>) -> Self {
        self.debug_assert_rpc_families_not_installed("with_host_git");
        self.installs.host_git = Some(host_git);
        self
    }

    /// The git operations this host was given, for the RPC handlers built over it.
    #[must_use]
    pub fn host_git(&self) -> Option<Arc<dyn tddy_git_api::api::HostGit>> {
        self.installs.host_git.clone()
    }

    /// The runner of git operations on a session's worktree this host was given.
    #[must_use]
    pub fn session_git_op_runner(
        &self,
    ) -> Option<Arc<dyn tddy_worktree_service_api::api::session_git_ops::SessionGitOpRunner>> {
        self.installs.session_git_op_runner.clone()
    }

    /// The worktree operations this host was given, or the refusal naming `what` was not done.
    pub(crate) fn host_worktrees(
        &self,
        what: &str,
    ) -> Result<Arc<dyn HostWorktrees>, tddy_rpc::Status> {
        self.installs
            .host_worktrees
            .clone()
            .ok_or_else(|| no_worktree_operations(what))
    }

    /// The git-gated worktree reads among the operations this host was given. `None` when it was
    /// given none: whoever reads with them refuses by name.
    pub(crate) fn worktree_files(&self) -> Option<Arc<dyn WorktreeFiles>> {
        self.installs
            .host_worktrees
            .clone()
            .map(|worktrees| worktrees as Arc<dyn WorktreeFiles>)
    }

    /// Share this daemon's model registry (builder), so an assistant defined in it is listed by
    /// `ListAgents` as a selectable agent.
    pub fn with_model_registry(
        mut self,
        registry: Arc<dyn tddy_model_registry_api::api::assistants::RegistryAssistants>,
    ) -> Self {
        self.debug_assert_rpc_families_not_installed("with_model_registry");
        self.installs.model_registry = Some(registry);
        self
    }

    /// Whether this daemon currently hosts the session room for `session_id` — the
    /// `SessionAdmissionService`'s `session_exists` check, exposed so a test fixture wiring the
    /// admission service against this daemon's rooms can build the same checker `main.rs` does
    /// without reaching into private fields.
    pub fn hosts_session(&self, session_id: &str) -> bool {
        self.ports.session_rooms.hosts(session_id)
    }

    /// Install the rooms this daemon hosts for its sessions (builder), shared with everything else
    /// that opens or closes rooms — Telegram's Delete path holds the same `Arc`. Without it nothing
    /// is hosted and closing is a no-op, which is right for a daemon with no room integration and
    /// wrong for one with, where a room opened here has to be closable from there.
    #[must_use]
    pub fn with_session_rooms(mut self, rooms: Arc<dyn SessionRooms>) -> Self {
        self.ports.session_rooms = rooms;
        self
    }

    /// Install what starts a coding-agent subagent for a conversation, what opens its conversation
    /// and what removes a headless one's files (builder). Without them a coding-agent conversation
    /// is refused.
    #[must_use]
    pub fn with_coding_agent_launcher(
        mut self,
        launcher: Arc<dyn tddy_coding_subagent_api::api::CodingAgentLauncher>,
        sessions: Arc<dyn tddy_coding_subagent_api::api::CodingAgentSessions>,
        headless_files: Arc<dyn tddy_coding_subagent_api::api::HeadlessConversationFiles>,
    ) -> Self {
        self.installs.coding_agent_starter = Some(CodingAgentStarter {
            launcher,
            sessions,
            headless_files,
        });
        self
    }

    /// Install the routes a headless coding agent's permission approvals are answered through
    /// (builder). Without them every approval is refused, and the exec-tool handler built from this
    /// host answers none. Apply it before the RPC families are installed.
    #[must_use]
    pub fn with_approval_routes(
        mut self,
        routes: Arc<dyn tddy_coding_subagent_api::api::ApprovalRouting>,
    ) -> Self {
        self.debug_assert_rpc_families_not_installed("with_approval_routes");
        self.installs.approval_routes = Some(routes);
        self
    }

    /// The routes approvals are answered through, when this host has them.
    #[must_use]
    pub fn approval_routes(
        &self,
    ) -> Option<Arc<dyn tddy_coding_subagent_api::api::ApprovalRouting>> {
        self.installs.approval_routes.clone()
    }

    /// Install where a start's harness profiles resolve from (builder) — the composition root's
    /// `<tddyhome>/agents` read, which `LaunchSessions::apply_harness_profile` asks. Without it a
    /// start's `agent` names no profile, the same as a host with an empty agents directory.
    #[must_use]
    pub fn with_harness_profiles(
        mut self,
        profiles: Arc<dyn tddy_discovery_api::api::harness_profile::HarnessProfileSource>,
    ) -> Self {
        self.ports.harness_profiles = profiles;
        self
    }

    /// Install the start-time warm-up gate (builder) — the probes a sandboxed cli-harness start
    /// runs its seeded agents through. Without it the gate is a no-op, which is right for a host
    /// with nothing to warm and wrong for one with, where an unreachable subagent must fail the
    /// start rather than stall its first prompt.
    #[must_use]
    pub fn with_agent_warmup(
        mut self,
        warmup: Arc<dyn tddy_discovery_api::api::warmup::AgentWarmup>,
    ) -> Self {
        self.ports.agent_warmup = warmup;
        self
    }

    /// Install what runs a model agent's conversation (builder). Without it an open of one is
    /// refused by name; a coding agent's conversation needs none.
    #[must_use]
    pub fn with_model_loops(
        mut self,
        loops: Arc<dyn tddy_discovery_api::api::subagent::ModelLoops>,
    ) -> Self {
        self.debug_assert_rpc_families_not_installed("with_model_loops");
        self.installs.model_loops = Some(loops);
        self
    }

    /// Install the delta rings of the session rooms this daemon hosts (builder). Without it every
    /// session has no room here, so no delta.
    #[must_use]
    pub fn with_session_delta_stores(
        mut self,
        stores: Arc<dyn tddy_session_activity::service::SessionDeltaStores>,
    ) -> Self {
        self.debug_assert_rpc_families_not_installed("with_session_delta_stores");
        self.ports.session_delta_stores = stores;
        self
    }

    /// Install what hosts a split session's room over a checkout on another daemon and issues its
    /// agent's join (builder). Without it split placement is refused, as on a daemon with no room
    /// integration.
    #[must_use]
    pub fn with_split_rooms(
        mut self,
        split_rooms: Arc<dyn tddy_daemon_extensions::SplitRoomHosting>,
    ) -> Self {
        self.debug_assert_rpc_families_not_installed("with_split_rooms");
        self.ports.split_rooms = split_rooms;
        self
    }

    /// Substitute the pre-session attachment staging base (builder pattern) — lets a test point
    /// staging at a `TempDir` it owns and assert *where* staged bytes land, instead of sharing the
    /// process temp dir with every other test run.
    pub fn with_staging_base_dir(mut self, staging_base_dir: PathBuf) -> Self {
        self.set_staging_base_dir(staging_base_dir);
        self
    }

    pub(crate) fn set_staging_base_dir(&mut self, staging_base_dir: PathBuf) {
        self.staging_base_dir = staging_base_dir;
    }

    /// How often the process of a registered tool session is looked at to see whether it has stopped
    /// (builder); a stopped session is no longer answered on its host-session socket. Replaces the
    /// daemon's sockets, so call it before any session starts.
    pub fn with_host_session_stop_watch_interval(mut self, interval: std::time::Duration) -> Self {
        self.host_session_sockets = Arc::new(
            super::host_session_socket::HostSessionSockets::with_stop_watch_interval(
                Arc::clone(&self.framing),
                &self.fs,
                interval,
            ),
        );
        self
    }

    /// Serve the host-session service on this host's per-user daemon sockets (`#agent-tools`
    /// 31/32) when `merged` — a binary host — instead of binding host sockets of its own. An
    /// embedded host serves its one socket itself, so it keeps binding its own host sockets. Call
    /// after [`Self::with_agent_tool_sockets`], whose set this registers on.
    pub fn with_host_sessions_merged(self, merged: bool) -> Self {
        if merged {
            self.host_session_sockets
                .serve_on(Arc::clone(&self.agent_tool_sockets));
        }
        self
    }

    /// Tell this host's sessions about these agent-tool sockets (builder) — the runtime's, whose
    /// placement matches its host and whose roster it installs once assembled. Call it before any
    /// session starts.
    #[must_use]
    pub fn with_agent_tool_sockets(
        mut self,
        sockets: Arc<tddy_daemon_kernel::agent_tool_sockets::AgentToolSockets>,
    ) -> Self {
        self.agent_tool_sockets = sockets;
        self
    }

    /// The agent-tool sockets this host's sessions are told about, shared rather than copied.
    #[must_use]
    pub fn agent_tool_sockets(
        &self,
    ) -> Arc<tddy_daemon_kernel::agent_tool_sockets::AgentToolSockets> {
        Arc::clone(&self.agent_tool_sockets)
    }

    /// Sign agents' credentials with this daemon's key and verify callers' through its key
    /// directory (builder). Pass the very value the daemon's auth entries were built with, so the
    /// credentials minted here are ones every gate on the fleet already trusts.
    pub fn with_session_tokens(
        mut self,
        tokens: tddy_daemon_auth_session_tokens::SessionTokens,
    ) -> Self {
        self.installs.session_tokens = Some(tokens);
        self
    }

    /// Shared agent-activity hub, so the sandbox tool path can publish through the same channel the
    /// `StreamSessionActivity` subscribers read.
    pub fn agent_activity_hub(&self) -> Arc<tddy_daemon_kernel::AgentActivityHub> {
        Arc::clone(&self.registries.agent_activity_hub)
    }

    /// The live frames of every daemon-run subagent conversation, shared by the recorder that publishes
    /// into them and the replay that tails them.
    pub fn conversation_frames(
        &self,
    ) -> Arc<tddy_daemon_kernel::conversation_frames::ConversationFrames> {
        Arc::clone(&self.registries.agent_conversation_frames)
    }

    /// The orchestrators' access requests waiting for the operator, shared by `RequestPathAccess`
    /// and the activity service's `ListPathAccessRequests` / `AnswerPathAccess` (`#orchestra` 6/9).
    pub fn path_access_requests(&self) -> tddy_session_activity::path_access::PathAccessRequests {
        self.registries.path_access_requests.clone()
    }

    /// [`Self::path_access_requests`] as the port an orchestrator's requests and grants go through.
    pub fn path_access(&self) -> Arc<dyn tddy_session_activity::api::path_access::PathAccess> {
        Arc::new(self.path_access_requests())
    }

    /// The permission prompts this daemon's claude-cli hooks hold open, shared by
    /// `AwaitQuestionAnswer` and the project-home `AnswerSessionPermission` tool (`#home-inbox` 6/8).
    pub fn pending_answers(&self) -> Arc<tddy_session_activity::pending_answers::PendingAnswers> {
        Arc::clone(&self.registries.pending_answers)
    }

    /// What delivers an orchestrator's answers to the hooks of [`Self::pending_answers`].
    pub fn session_answers(
        &self,
    ) -> Arc<dyn tddy_session_activity::api::session_answers::SessionAnswers> {
        Arc::new(tddy_session_activity::answers::HostSessionAnswers {
            pending: self.pending_answers(),
            fs: self.fs(),
        })
    }

    /// The task registry this host shares with its session manager.
    pub fn task_registry(&self) -> Arc<dyn Tasks> {
        Arc::clone(&self.task_registry)
    }

    /// Substitute the session-notification bus (builder pattern).
    ///
    /// [`Self::new`] installs none. `runtime.rs` installs the daemon's bus — Telegram's subscriber
    /// beside the `StreamSessionNotifications` relay — and a test installs one to record what a
    /// publish reached.
    pub fn with_session_notification_bus(
        mut self,
        bus: Arc<crate::session_notifications::SessionNotificationBus>,
    ) -> Self {
        self.installs.session_notification_bus = Some(bus);
        self
    }

    /// Adopt the daemon's hook-follower registry (builder pattern): the registry the
    /// notification bus's target-inbox subscriber delivers through, so both share the one
    /// the re-attached target chains register into (#host-launch 4/5).
    pub fn with_remote_hook_followers(
        mut self,
        followers: tddy_agent_launch::remote_hook_follower::RemoteHookFollowers,
    ) -> Self {
        self.registries.remote_hook_followers = followers;
        self
    }

    /// Attach an idle-timeout tracker to this service (builder pattern).
    ///
    /// When set, every RPC handler calls `tracker.record_activity()` so the relay daemon does
    /// not self-terminate while a client is actively using the service.
    pub fn with_idle_tracker(
        mut self,
        tracker: Arc<crate::relay_idle::IdleTimeoutTracker>,
    ) -> Self {
        self.debug_assert_rpc_families_not_installed("with_idle_tracker");
        self.registries.rpc_activity = crate::relay_idle::rpc_activity_on(tracker);
        self
    }

    /// Substitute the eligible-daemon source (builder pattern) — the live roster every host-facing
    /// handler joins against.
    ///
    /// Without this a test can only ever see the machine it runs on, so "a *remote* host is
    /// online" would be unprovable and the difference between `online` and `is_local` would go
    /// unpinned.
    pub fn with_eligible_daemon_source(
        mut self,
        eligible_daemon_source: Arc<dyn EligibleDaemonSource>,
    ) -> Self {
        self.set_eligible_daemon_source(eligible_daemon_source);
        self
    }

    pub(crate) fn set_eligible_daemon_source(
        &mut self,
        eligible_daemon_source: Arc<dyn EligibleDaemonSource>,
    ) {
        self.debug_assert_rpc_families_not_installed("with_eligible_daemon_source");
        self.peer_routing
            .set_eligible_daemon_source(eligible_daemon_source);
    }

    /// Substitute what builds a sandboxed workspace session's jail (builder pattern) — lets a test
    /// prove which calls reach the jail, and what a start does when one cannot be built, without a
    /// kernel sandbox on the machine running it.
    pub fn with_workspace_sandbox_provisioner(
        mut self,
        provisioner: Arc<dyn tddy_daemon_sandbox::api::WorkspaceSandboxProvisioner>,
    ) -> Self {
        self.set_workspace_sandbox_provisioner(provisioner);
        self
    }

    pub(crate) fn set_workspace_sandbox_provisioner(
        &mut self,
        provisioner: Arc<dyn tddy_daemon_sandbox::api::WorkspaceSandboxProvisioner>,
    ) {
        self.workspace_sandbox_provisioner = provisioner;
    }

    /// Override the `StreamSessionAgents` keepalive cadence (builder pattern) — lets tests observe a
    /// re-sent roster without waiting the production eight seconds for it.
    pub fn with_roster_keepalive_interval(mut self, interval: Duration) -> Self {
        self.set_roster_keepalive_interval(interval);
        self
    }

    pub(crate) fn set_roster_keepalive_interval(&mut self, interval: Duration) {
        self.roster_keepalive_interval = interval;
    }

    /// The three things every routing decision here is made from: the configuration that says which
    /// instance id is *this* daemon's, the live roster of everyone else, and the resolver that turns
    /// a session token into the operator asking.
    ///
    /// Published together because they are only meaningful together — an instance id means nothing
    /// without the config, and a roster means nothing to a caller the resolver does not know.
    /// `runtime.rs` hands the same three to `tddy-host-service`, so "who can I route to" has one
    /// answer across both services; an acceptance suite waiting for a peer to appear asks the host
    /// service and must ask it against *this* roster, or it waits on a different one.
    #[must_use]
    pub fn routing_view(
        &self,
    ) -> (
        DaemonConfig,
        Arc<dyn EligibleDaemonSource>,
        tddy_daemon_kernel::SessionUserResolver,
    ) {
        (
            self.config.clone(),
            Arc::clone(self.peer_routing.eligible_daemon_source()),
            Arc::clone(&self.user_resolver),
        )
    }
}

mod rpc_activity;
mod stores;
mod svc_credential_builders;
mod svc_git_port_builders;
mod svc_room_builders;
mod svc_session_tools_builder;
mod svc_usage_builders;

#[cfg(test)]
mod tests {
    use super::*;

    /// The default staging base is a fixed, greppable root under the directory the host clears, so
    /// an operator who configures nothing still gets a root that a restart empties.
    ///
    /// The complementary property — that staged bytes never land under `{tddy_data_dir}/staging/`,
    /// where they used to survive every restart — is asserted against a real configured data dir
    /// by `staged_files_land_under_the_temp_staging_root_and_never_under_the_data_dir`
    /// (`tddy-session-files`' wiring tests); there is no data dir to compare against here, because
    /// this default is derived without one.
    #[test]
    fn the_default_staging_base_is_a_named_root_under_the_directory_the_host_clears() {
        // Given / When
        let base = default_staging_base_dir();

        // Then — a fixed segment, which the docs, the fixtures and the operator all name it by
        assert_eq!(
            base.file_name().and_then(|s| s.to_str()),
            Some("tddy-staging"),
            "the staging root must be named, not an anonymous temp directory: {base:?}"
        );

        // And — inside the directory the OS designates as temporary, which is what clears it
        let temp_dir = std::env::temp_dir();
        assert!(
            base.starts_with(&temp_dir),
            "the staging root must sit under {temp_dir:?}, was {base:?}"
        );
    }
}
