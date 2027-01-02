//! The host's constant field groups, regrouped out of `DaemonSessionHost` (the operator
//! consented to this hand regrouping, 2026-12-06): the ports every host starts unwired, the
//! installs every `with_*` fills in later, and the fresh in-memory registries. The fields keep
//! their names and their doc comments; the host holds one field per group, and the access site
//! gains one hop (`self.metrics` became `self.installs.metrics`).

use std::sync::Arc;

/// The ports a host starts with, every one a no-op the composition root replaces through a
/// `with_*` on an integrated daemon.
#[derive(Clone)]
pub(crate) struct HostPorts {
    /// Who is in a room, from the room server's own listing. Agent-clone provisioning reads it to
    /// know whether a session's room already exists.
    /// [`tddy_daemon_extensions::NoRoomDirectory`] until the composition root installs an
    /// integration with [`DaemonSessionHost::with_room_directory`].
    pub(super) room_directory: Arc<dyn tddy_daemon_extensions::RoomDirectory>,
    /// Mints the access token a participant joins a room with.
    /// [`tddy_daemon_extensions::NoRoomTokens`] until [`DaemonSessionHost::with_room_tokens`].
    pub(super) room_tokens: Arc<dyn tddy_daemon_extensions::RoomTokenMinter>,
    /// How this daemon joins a room as a client. [`tddy_session_agents::agent_host_callbacks::NoRoomTransport`] until
    /// [`DaemonSessionHost::with_room_connector`].
    pub(super) room_connector: Arc<dyn tddy_session_agents::agent_host_callbacks::RoomConnector>,
    /// The delta rings of the session rooms this daemon hosts, which `StreamAgentActivityDelta`
    /// answers from. Answers "no room here" for every session until
    /// [`DaemonSessionHost::with_session_delta_stores`].
    pub(super) session_delta_stores: Arc<dyn tddy_session_activity::service::SessionDeltaStores>,
    /// Publishes to everyone in a session's room on a topic.
    /// [`tddy_daemon_extensions::NoRoomBroadcast`] until [`DaemonSessionHost::with_room_broadcast`].
    pub(super) room_broadcast: Arc<dyn tddy_daemon_extensions::RoomBroadcast>,
    /// The per-worktree rooms this daemon hosts, keyed by the session owning each checkout
    /// (`docs/ft/daemon/session-room.md`); `DeleteSession` closes one again.
    /// [`tddy_daemon_extensions::NoSessionRooms`] until [`DaemonSessionHost::with_session_rooms`].
    pub(super) session_rooms: Arc<dyn tddy_daemon_extensions::SessionRooms>,
    /// The per-session registry of owning daemons this daemon (as the facilitating daemon) has
    /// admitted to its session rooms — the room-admission handshake (PRD § "What attach does"
    /// step 3). The admission RPC refreshes entries here; the attach path records the first admit;
    /// the detach path revokes an owning daemon when its last agent in a session goes; the
    /// session-delete path revokes every owning daemon a session admitted at once.
    pub(super) session_admissions: Arc<dyn tddy_daemon_extensions::RoomAdmission>,
    /// What extends a session's reach beyond this host when it is connected to — see
    /// [`tddy_daemon_extensions::SessionReach`]. [`tddy_daemon_extensions::NoSessionReach`] until
    /// the composition root installs an integration with [`DaemonSessionHost::with_session_reach`].
    pub(super) session_reach: Arc<dyn tddy_daemon_extensions::SessionReach>,
    /// What serves a session's terminal to participants outside this host — see
    /// [`tddy_daemon_extensions::TerminalExposure`]. [`tddy_daemon_extensions::NoTerminalExposure`]
    /// until the composition root installs an integration with [`DaemonSessionHost::with_terminal_exposure`].
    pub(super) terminal_exposure: Arc<dyn tddy_daemon_extensions::TerminalExposure>,
    /// How a split session's room is hosted over a checkout on another daemon, and the join its
    /// agent is spawned with — see [`tddy_daemon_extensions::SplitRoomHosting`].
    /// [`tddy_daemon_extensions::NoSplitRooms`], which refuses split placement, until the
    /// composition root installs an integration with [`DaemonSessionHost::with_split_rooms`].
    pub(super) split_rooms: Arc<dyn tddy_daemon_extensions::SplitRoomHosting>,
    /// Reads a Coder account's deployment URL and token from its owner's vault, for a session
    /// whose target is a Coder workspace: asked at the start and again at every resume, as the
    /// caller's subject (`tddy_agent_launch::coder_target::shell_for_coder_target`).
    /// [`tddy_agent_launch::coder_target::NoCoderAccounts`] until
    /// [`DaemonSessionHost::with_coder_credentials`].
    pub(super) coder_credentials:
        Arc<dyn tddy_host_service_api::api::coder_workspaces::CoderCredentialSource>,
    /// Where a start's harness profiles resolve from — the `<tddyhome>/agents` directory read
    /// through the discovery port.
    /// [`tddy_discovery_api::api::harness_profile::NoHarnessProfiles`] until
    /// [`DaemonSessionHost::with_harness_profiles`].
    pub(super) harness_profiles:
        Arc<dyn tddy_discovery_api::api::harness_profile::HarnessProfileSource>,
    /// The start-time warm-up gate a sandboxed cli-harness start runs its seeded agents through.
    /// [`tddy_discovery_api::api::warmup::NoAgentWarmup`] until
    /// [`DaemonSessionHost::with_agent_warmup`].
    pub(super) agent_warmup: Arc<dyn tddy_discovery_api::api::warmup::AgentWarmup>,
    /// The `demo_vm.DemoVmService` this host serves. One that refuses every call until the
    /// composition root installs one with [`DaemonSessionHost::with_demo_vm`].
    pub(super) demo_vm: Arc<dyn tddy_rpc::RpcService>,
    /// What finds the workflow recipe a managed session is driven by. `None`, which refuses such a
    /// start or resume, until the composition root installs one with
    /// [`DaemonSessionHost::with_workflow_recipes`].
    pub(super) workflow_recipes:
        Option<Arc<dyn tddy_workflow_recipes_api::api::recipe_resolver::WorkflowRecipes>>,
    /// What makes this host's session files. One that refuses everything but a start with no
    /// attachment until the composition root installs one with
    /// [`DaemonSessionHost::with_session_files`].
    pub(super) session_files:
        Arc<dyn tddy_session_files_api::api::host_session_files::HostSessionFilesSource>,
    /// What reads the launch scripts cached in the tddy home, for a start or resume on a target.
    /// `None`, which refuses such a launch, until the composition root installs one with
    /// [`DaemonSessionHost::with_launch_scripts`].
    pub(super) launch_scripts:
        Option<Arc<dyn tddy_host_roster_api::api::launch_scripts::CachedLaunchScripts>>,
    /// What captures an agent that outlives its stop grace or goes quiet mid-turn. One that
    /// refuses every capture until [`DaemonSessionHost::with_agent_capturer`].
    pub(super) agent_capturer: Arc<dyn tddy_process_capture_api::api::AgentCapturer>,
    /// What indexes a session's worktree for a start that asked for a semantic index. One that
    /// refuses every such start until [`DaemonSessionHost::with_semantic_indexer`].
    pub(super) semantic_indexer: Arc<dyn tddy_semantic_index_api::api::SemanticIndexer>,
}
impl HostPorts {
    /// The unwired port set: every surface refuses or no-ops until the composition root
    /// installs the real one with its `with_*`.
    pub(super) fn unwired() -> Self {
        Self {
            room_directory: Arc::new(tddy_daemon_extensions::NoRoomDirectory),
            room_tokens: Arc::new(tddy_daemon_extensions::NoRoomTokens),
            room_connector: Arc::new(tddy_session_agents::agent_host_callbacks::NoRoomTransport),
            session_delta_stores: Arc::new(tddy_session_activity::NoSessionDeltaStores),
            room_broadcast: Arc::new(tddy_daemon_extensions::NoRoomBroadcast),
            session_rooms: Arc::new(tddy_daemon_extensions::NoSessionRooms),
            session_admissions: Arc::new(tddy_daemon_extensions::NoRoomAdmission),
            session_reach: Arc::new(tddy_daemon_extensions::NoSessionReach),
            terminal_exposure: Arc::new(tddy_daemon_extensions::NoTerminalExposure),
            split_rooms: Arc::new(tddy_daemon_extensions::NoSplitRooms),
            coder_credentials: Arc::new(tddy_agent_launch::coder_target::NoCoderAccounts),
            harness_profiles: Arc::new(tddy_discovery_api::api::harness_profile::NoHarnessProfiles),
            agent_warmup: Arc::new(tddy_discovery_api::api::warmup::NoAgentWarmup),
            demo_vm: super::svc_demo_vm_ports::no_demo_vm_service(),
            workflow_recipes: None,
            session_files: Arc::new(super::svc_session_files_wiring::NoSessionFiles),
            launch_scripts: None,
            agent_capturer: Arc::new(super::svc_agent_capture_wiring::NoAgentCapturer),
            semantic_indexer: Arc::new(super::svc_semantic_index_wiring::NoSemanticIndexer),
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct HostInstalls {
    /// Each operator's open credential vault, where the GitHub access token their login granted is
    /// sealed — the credential the PR-status reads act with. `None` (no `auth_storage` configured)
    /// means a real login's PR status reads as *unavailable*, never as "no PR".
    pub(super) credential_vaults: Option<Arc<dyn tddy_credentials_api::api::CredentialVaults>>,
    /// Asks GitHub who an account's token belongs to, installed by the composition root
    /// ([`DaemonSessionHost::with_account_identity_probe`]). `None` refuses to derive a commit
    /// identity.
    pub(super) account_identity_probe:
        Option<tddy_agent_launch::session_acting_identity::AccountIdentityProbe>,
    /// What a locked vault's owner is asked for its passphrase through. `None` (unwired) means a
    /// start settles nothing and vault reads fail per-read, as before `#vault-prompt` 3/5.
    pub(super) vault_gate: Option<Arc<dyn tddy_accounts_api::api::VaultGate>>,
    /// This daemon's session-token signer and the verifier for every daemon's tokens — the same
    /// value `tddy_daemon_auth::build_auth_entries_with` built the RPC gate from. What mints an
    /// agent's own credential for a split or jailed-codebase session. `None` means this daemon
    /// signs nothing, and a placement that needs a minted credential is refused.
    pub(super) session_tokens: Option<tddy_daemon_auth_session_tokens::SessionTokens>,
    /// What starts a coding-agent subagent for a conversation; `None` until
    /// [`DaemonSessionHost::with_coding_agent_launcher`].
    pub(super) coding_agent_starter:
        Option<tddy_session_agents::agent_host_callbacks::CodingAgentStarter>,
    /// What evaluates sessions' usage bindings; `None` until
    /// [`DaemonSessionHost::with_usage_accounting`], which refuses every read of usage.
    pub(super) usage: Option<Arc<dyn tddy_usage_api::api::UsageAccounting>>,
    /// The routes a headless coding agent's permission approvals are answered through; `None` until
    /// [`DaemonSessionHost::with_approval_routes`], which refuses every approval.
    pub(super) approval_routes: Option<Arc<dyn tddy_coding_subagent_api::api::ApprovalRouting>>,
    /// This daemon's model registry, whose assistants are selectable agents alongside the
    /// `allowed_agents` config entries. `None` means no registry is wired (a test fixture), in
    /// which case `ListAgents` reports the config entries alone.
    pub(super) model_registry:
        Option<Arc<dyn tddy_model_registry_api::api::assistants::RegistryAssistants>>,
    // No bus until one is installed with `with_session_notification_bus`: the subscribers
    // are the daemon's to choose, and this service names none of them.
    /// Where this daemon publishes its session notifications
    /// (`docs/ft/daemon/session-notifications.md`). `None` means
    /// nothing is listening: publishing is skipped, and `StreamSessionNotifications` has no feed to
    /// hand a client.
    pub(super) session_notification_bus:
        Option<Arc<crate::session_notifications::SessionNotificationBus>>,
    /// The project notification log the daemon registered on that bus, which the project-home
    /// `WaitProjectNotifications` and `ReadProjectNotifications` tools read (`#home-inbox` 7/8).
    /// `None` on a host with none installed, whose tools then refuse.
    pub(super) project_notification_log:
        Option<Arc<dyn tddy_session_activity::api::project_notifications::ProjectNotifications>>,
    /// The project-home watch tools' watches, waits and inbox (`#activity-wake` 2/3); `None` on a
    /// host with none.
    pub(super) session_watches:
        Option<Arc<dyn tddy_session_activity::api::session_inbox::SessionFollowing>>,
    /// This host's automations (`#automations` 2/4), installed by the composition root.
    pub(super) automations:
        Option<Arc<dyn tddy_automations_api::api::host_automations::HostAutomations>>,
    /// Settles the SSH key of the daemon's own git — the add-project clone, the work-queue fetch
    /// (`#key-unlock` 5/7); `None` runs that git as before.
    pub(super) git_key_gate:
        Option<Arc<dyn tddy_worktree_service_api::api::git_key_gate::GitKeyGate>>,
    /// What starts git and drives a target on behalf of a session's worktree, installed by the
    /// composition root ([`DaemonSessionHost::with_host_worktrees`]). `None` refuses, by name, the
    /// work that needs it.
    pub(super) host_worktrees:
        Option<Arc<dyn tddy_worktree_service_api::api::host_worktrees::HostWorktrees>>,
    /// The git sessions' worktrees are cut, read and pushed with, installed by the composition
    /// root ([`DaemonSessionHost::with_host_git`]). `None` refuses, by name, the work that needs
    /// it.
    pub(super) host_git: Option<Arc<dyn tddy_git_api::api::HostGit>>,
    /// What a running session settles its owner's locked vault with — the agent's GitHub token, a
    /// resume, the work-item and work-queue tools (`#vault-prompt` 5/5); `None` refuses a locked
    /// vault at once, as before.
    pub(super) session_vault_settle:
        Option<tddy_agent_launch::session_vault_settle::SessionVaultSettle>,
    /// This host's recorded metrics (`#bounds` 12/13), installed by the composition root.
    pub(super) metrics_store: Option<Arc<dyn tddy_metrics_store_api::api::MetricHistory>>,
    /// The central watch over each project's remote trunk (`#orchestra` 5/9); `None` on a host
    /// with none.
    pub(super) trunk_watching: Option<Arc<super::svc_trunk_watch_wiring::TrunkWatching>>,
    // No metrics until the composition root installs them with `with_metrics`.
    /// The watcher of every split session's codebase host, and the liveness it prunes by;
    /// `None` on a host whose composition installed none.
    pub(super) codebase_watching: Option<Arc<super::svc_codebase_watch_wiring::CodebaseWatching>>,
    /// The daemon's Prometheus metrics, installed by the composition root with
    /// [`DaemonSessionHost::with_metrics`]. `None` on a host with no `metrics:` section, whose starts are
    /// then uncounted — and on every test host, which asserts outcomes, not counters.
    pub(super) metrics: Option<Arc<dyn tddy_metrics_api::api::MetricsRecorder>>,
    /// The RPC families served above this crate, installed last by the composition root with
    /// [`DaemonSessionHost::with_rpc_families`]. `None` until then, and [`DaemonSessionHost::rpc_families`] refuses rather
    /// than serving a room without them — see [`crate::rpc_families`], which owns it (hence
    /// `pub(crate)`).
    // Installed by the composition root once the handlers above this crate are built
    // from this host (`with_rpc_families`).
    pub(crate) rpc_families: Option<Arc<dyn crate::rpc_families::DaemonRpcFamilies>>,
    /// Where a clone's `SSH_ASKPASS` helper asks for a key passphrase. `None` on a host the
    /// daemon runtime did not build.
    pub(super) askpass: Option<tddy_agent_launch::launch_ports::OperatorAskers>,
    /// What makes a locked SSH key usable for a clone, a target or a session's agent
    /// ([`DaemonSessionHost::with_key_settler`]). `None` refuses, by name, every settle.
    pub(super) key_settler: Option<Arc<dyn tddy_ssh_key_api::api::KeySettler>>,
    /// What starts a tab's jail in place of the launch topic's own; `None` but on a host a test
    /// gave a double ([`DaemonSessionHost::with_tab_jail_spawn`]).
    pub(super) tab_jail_spawn: Option<Arc<dyn tddy_daemon_sandbox::tab_jails::TabJailSpawn>>,
    /// What resolves a target session's target for its tabs in place of the launch topic's own;
    /// `None` but on a host a test gave a double ([`DaemonSessionHost::with_tab_target_shell`],
    /// `#session-liveness` 6/8).
    pub(super) tab_target_shell:
        Option<Arc<dyn tddy_agent_launch::tab_target_shell::TabTargetShell>>,
    /// Which shell a restored shell or jailed tab runs; `None` until the composition root installs
    /// one with [`DaemonSessionHost::with_login_shells`].
    pub(super) login_shells: Option<Arc<dyn tddy_terminal_rpc_api::api::LoginShells>>,
    /// What serves a session room's terminals; `None` until the composition root installs one with
    /// [`DaemonSessionHost::with_terminal_serving`], which refuses to open a room until then.
    pub(super) terminal_serving: Option<Arc<dyn tddy_terminal_rpc_api::api::TerminalServing>>,
    /// What opens the shell an exec tool of a session on an ssh host runs on; `None` until the
    /// composition root installs one with [`DaemonSessionHost::with_ssh_shells`], which refuses
    /// every such call.
    pub(super) ssh_shells: Option<Arc<dyn tddy_remote_shell_api::api::SshShells>>,
    /// What runs and lists the exec tools of sessions, installed by the composition root
    /// ([`DaemonSessionHost::with_session_tools`]). `None` refuses, by name, every call that
    /// needs it.
    pub(super) session_tools: Option<tddy_tool_engine_api::api::session_tools::SessionTools>,
    /// What clones a project during `STEP_CLONE` in place of the host's clone backend; `None`
    /// except when a test installs a double ([`DaemonSessionHost::with_project_cloner`]).
    pub(super) project_cloner: Option<Arc<dyn tddy_agent_launch::project_cloner::ProjectCloner>>,
    /// What cuts a local session worktree in place of `create_session_worktree`; `None` except
    /// when a test installs a double ([`DaemonSessionHost::with_worktree_cut`]).
    pub(super) worktree_cut: Option<Arc<dyn tddy_session_split::worktree_cut::WorktreeCut>>,
    /// What keeps a subagent conversation's work in a worktree of its own, installed by the
    /// composition root ([`DaemonSessionHost::with_conversation_worktrees`]). `None` refuses
    /// everything that needs one.
    pub(super) conversation_worktrees: Option<
        Arc<
            dyn tddy_subagent_worktree_api::api::conversation_worktrees::ConversationWorktreeSource,
        >,
    >,
    /// What keeps a hosted agent clone equal to its session, installed by the composition root
    /// ([`DaemonSessionHost::with_session_mirrors`]). `None` refuses to hold a clone.
    pub(super) session_mirrors:
        Option<Arc<dyn tddy_session_sync_api::api::mirrors::SessionMirrors>>,
    /// What runs a model agent's conversation, installed by the composition root
    /// ([`DaemonSessionHost::with_model_loops`]). `None` refuses to open one.
    pub(super) model_loops: Option<Arc<dyn tddy_discovery_api::api::subagent::ModelLoops>>,
    /// What runs project-home session git ops in place of `run_git_op`; `None` except when a test
    /// installs a double ([`DaemonSessionHost::with_session_git_op_runner`]).
    pub(super) session_git_op_runner:
        Option<Arc<dyn tddy_worktree_service_api::api::session_git_ops::SessionGitOpRunner>>,
    /// The clock session-start deadlines are measured on; `None` uses `RuntimeStartClock`
    /// ([`DaemonSessionHost::with_start_clock`]).
    pub(super) start_clock: Option<Arc<dyn tddy_agent_launch::start_deadline::StartClock>>,
}

#[derive(Clone)]
pub(crate) struct HostRegistries {
    /// The jails of sandboxed sessions' jailed shell tabs, one per tab (`#session-liveness` 5/8).
    pub(super) tab_jails: Arc<tddy_daemon_sandbox::tab_jails::TabJails>,
    /// What rebuilds one that died mid-call. Shared across clones for the same reason the registry
    /// is: "rebuilt once" is only true if every tool call of a session queues on the same gate.
    pub(super) jail_relaunch: Arc<super::jail_relaunch::JailRelaunch>,
    /// The relay's idle tracker, when it has one — bumped on every RPC call, here and by the
    /// families served above this crate, which hold the same one.
    pub(super) rpc_activity: crate::relay_idle::RpcActivity,
    /// Live pub/sub hub for agent-activity records (StreamSessionActivity) plus the PreToolUse /
    /// PostToolUse pending-call pairing state. Shared with the sandbox tool handler so both the
    /// hook path and the in-jail tool path publish through the same channel.
    pub(super) agent_activity_hub: Arc<tddy_daemon_kernel::AgentActivityHub>,
    /// The live frames of every daemon-run subagent conversation. One channel per conversation, shared
    /// by the session-agents recorder that publishes into it and the activity replay that tails it.
    pub(super) agent_conversation_frames:
        Arc<tddy_daemon_kernel::conversation_frames::ConversationFrames>,
    /// The permission prompts claude-cli hooks hold open for an orchestrator's answer: what
    /// `AwaitQuestionAnswer` waits in and `AnswerSessionPermission` delivers to (`#home-inbox` 6/8).
    pub(super) pending_answers: Arc<tddy_session_activity::pending_answers::PendingAnswers>,
    /// An orchestrator's access requests waiting for the operator (`#orchestra` 6/9), shared by the
    /// tool that records them and the activity service that lists and answers them.
    pub(super) path_access_requests: tddy_session_activity::path_access::PathAccessRequests,
    /// What each agent session's own conversation says its agent is doing
    /// (`docs/ft/daemon/agent-session-status.md`), which `ListSessions` reports. Beside the hub it
    /// subscribes to, and shared across clones so the seed a listing paid for is not re-read by the
    /// next one.
    pub(super) session_agent_inference:
        Arc<crate::session_agent_inference::SessionAgentInferenceStore>,
    /// The hook-log followers of this daemon's target sessions, shared with every
    /// [`LaunchSessions`] built from it, so a start registers one and a delete stops it.
    pub(super) remote_hook_followers: tddy_agent_launch::remote_hook_follower::RemoteHookFollowers,
    /// The checkouts this daemon holds on *other* daemons' behalf — the other half of the same
    /// feature, and deliberately a separate map: a daemon is routinely both, and merging the two
    /// would let a clone this daemon hosts answer a question about one it commissioned.
    pub(super) hosted_agent_clones: Arc<crate::session_agent_clone::HostedAgentClones>,
    /// Open conversations with roster agents, keyed by conversation id. Local entries hold a live
    /// turn loop here; remote entries hold only the routing, because the loop runs on the owning
    /// daemon.
    pub(super) agent_conversations: Arc<tddy_session_agents::OpenAgentConversations>,
    /// This host's notification relay once it starts, shared with the exec-tool handler that
    /// starts it (`n5`): the activity service asks its follow interests whether anything wants a
    /// session's `activity` events, and the relay itself starts later, on the daemon's wiring.
    pub(super) notification_relay: Arc<
        std::sync::OnceLock<
            Arc<dyn tddy_session_activity::api::notification_relay::NotificationRelaying>,
        >,
    >,
    /// This host's own handle, installed once the top-level `Arc` exists (`runtime::build`), from
    /// which each jail's sandbox-IPC bridge is built. Weak: it is a field of the host itself.
    pub(super) sandbox_rpc_bridge:
        Arc<std::sync::OnceLock<std::sync::Weak<super::DaemonSessionHost>>>,
    /// The close running for each session (docs/ft/daemon/session-liveness.md § Closing a
    /// session): closes of different sessions run at once, a second of one session is refused.
    pub(super) session_closes: Arc<super::svc_close_session::SessionCloses>,
    /// The one `WatchSessions` feed per OS user, shared with every [`LaunchSessions`] of this host.
    pub(super) session_list_feeds:
        Arc<tddy_agent_launch::session_list_feed_ports::SessionListFeeds>,
}
impl HostRegistries {
    /// The fresh stores a host starts with, all reading `fs`.
    pub(super) fn new(fs: std::sync::Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self {
            tab_jails: Arc::new(tddy_daemon_sandbox::tab_jails::TabJails::new()),
            jail_relaunch: Arc::new(super::jail_relaunch::JailRelaunch::default()),
            rpc_activity: crate::relay_idle::RpcActivity::default(),
            agent_activity_hub: Arc::new(tddy_daemon_kernel::AgentActivityHub::default()),
            agent_conversation_frames: Arc::new(
                tddy_daemon_kernel::conversation_frames::ConversationFrames::default(),
            ),
            pending_answers: Arc::new(tddy_session_activity::pending_answers::PendingAnswers::new()),
            path_access_requests: tddy_session_activity::path_access::PathAccessRequests::new(
                std::sync::Arc::clone(&fs),
            ),
            session_agent_inference: Arc::new(
                crate::session_agent_inference::SessionAgentInferenceStore::new(fs),
            ),
            remote_hook_followers:
                tddy_agent_launch::remote_hook_follower::RemoteHookFollowers::new(),
            hosted_agent_clones: Arc::new(crate::session_agent_clone::HostedAgentClones::new()),
            agent_conversations: Arc::new(tddy_session_agents::OpenAgentConversations::new()),
            notification_relay: Arc::new(std::sync::OnceLock::new()),
            sandbox_rpc_bridge: Arc::new(std::sync::OnceLock::new()),
            session_closes: Arc::new(super::svc_close_session::SessionCloses::default()),
            session_list_feeds: Arc::new(
                tddy_agent_launch::session_list_feed_ports::SessionListFeeds::new(),
            ),
        }
    }
}
