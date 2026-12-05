//! ConnectionService implementation for daemon session/tool management.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crate::cli_session_manager::CliSessionManager;
use crate::config::DaemonConfig;
use tddy_spawn::spawn_worker;
use tddy_task::TaskRegistry;

// Bound for the extracted test modules, which reach the code under test through `use super::*`.
// The lib itself no longer names any of these — every user moved into `connection_service/` — so a
// plain `use` would be an unused import there. `#[cfg(test)]` keeps them out of the lib build
// entirely rather than trading a resolution error for a lint.
#[cfg(test)]
use std::path::Path;
#[cfg(test)]
#[cfg(test)]
#[cfg(test)]
use tddy_core::session_lifecycle::unified_session_dir_path;
#[cfg(test)]
use tddy_core::Changeset;
#[cfg(test)]
#[cfg(test)]
use tddy_daemon_kernel::daemon_identity::local_instance_id_for_config;
#[cfg(test)]
use tddy_rpc::Request;
#[cfg(test)]
use tddy_service::proto::exec_tools::ExecuteToolRequest;
#[cfg(test)]
use tddy_service::proto::session::SessionService as SessionServiceTrait;
#[cfg(test)]
use tddy_service::proto::session::{SessionAttachment, SplitAgentPlacement};
#[cfg(test)]
use tddy_service::proto::session::{Signal, SignalSessionRequest, StartSessionRequest};

#[cfg(test)]
pub(crate) use service_util::*;
/// The deadlines every clone and supervised spawn runs under — shared with the project handlers in
/// `tddy-daemon-rpc`, which clone repositories the way session starts do.
pub use service_util::{await_supervised_with_timeout, spawn_blocking_with_timeout};

/// Stream adapter backed by an unbounded mpsc channel carrying `Result<T, Status>` items — used for
/// server-streaming RPCs (e.g. `StreamExecuteTool`) whose frames may carry a mid-stream status. The
/// one definition is `tddy-worktree-service`'s; this path stays for the callers that name it here.
pub use tddy_worktree_service::stream::MpscResultStream;

pub use crate::connection_service::roster_keepalive::ROSTER_KEEPALIVE_INTERVAL;

// The "two of them fit inside the deadline" above is the whole reason this cadence is safe, and it
// is a relation between two constants in two modules — exactly the kind that is edited on one side.
// Checked here rather than in a test so raising either one cannot compile.
const _: () = assert!(
    ROSTER_KEEPALIVE_INTERVAL.as_millis() * 2
        < tddy_daemon_kernel::peer_forwarding::PEER_FORWARD_STREAM_IDLE_TIMEOUT.as_millis(),
    "two roster keepalives must fit inside a relay's idle deadline, or one lost frame ends a \
     forwarded subscription"
);

pub use tddy_demo_vm_service::{activity_hub, demo_vm_coordinate_handlers, demo_vm_service};

/// ConnectionService implementation.
///
/// `Clone` is a shallow, shared clone: every mutable field is behind an `Arc`, so a clone talks to
/// the same session managers, registries and caches. The server-streaming handlers need it — they
/// hand the work to a `tokio::spawn`ed producer task, which must own a `'static` service.
#[derive(Clone)]
pub struct DaemonSessionHost {
    config: DaemonConfig,
    #[allow(dead_code)]
    // Kept for API compatibility; callers pass a resolver but tddy_data_dir is used directly.
    sessions_base_for_user: tddy_daemon_kernel::SessionsBaseResolver,
    tddy_data_dir: PathBuf,
    user_resolver: tddy_daemon_kernel::SessionUserResolver,
    spawn_client: Option<Arc<spawn_worker::SpawnClient>>,
    /// Chosen once at startup, beside `spawn_client`: the privileged backend this host spawns and
    /// clones through. Never re-derived from config.
    spawn_backend: tddy_spawn::supervisor_client::SpawnBackendChoice,
    /// The peers this daemon may route a request to and the common-room slot it forwards through —
    /// shared with the families served above this crate, which route against the same roster.
    peer_routing: crate::peer_routing::PeerRouting,
    /// Where each presenter event of a workflow session goes besides the notification bus — the
    /// Telegram chat surface, on a daemon that has one; `NoOperatorChannel` when none is configured.
    operator_channel: tddy_daemon_kernel::operator_channel::SharedOperatorChannel,
    cli_manager: Arc<CliSessionManager>,
    /// Sandboxed claude-cli sessions (darwin Seatbelt).
    sandbox_manager: Arc<tddy_daemon_sandbox::sandbox_session::SandboxSessionManager>,
    /// The jails of sandboxed sessions' jailed shell tabs, one per tab (`#session-liveness` 5/8).
    tab_jails: Arc<tddy_daemon_sandbox::tab_jails::TabJails>,
    /// What starts a tab's jail in place of the launch topic's own; `None` but on a host a test
    /// gave a double ([`Self::with_tab_jail_spawn`]).
    tab_jail_spawn: Option<Arc<dyn tddy_daemon_sandbox::tab_jails::TabJailSpawn>>,
    /// What resolves a target session's target for its tabs in place of the launch topic's own;
    /// `None` but on a host a test gave a double ([`Self::with_tab_target_shell`],
    /// `#session-liveness` 6/8).
    tab_target_shell: Option<Arc<dyn tddy_agent_launch::tab_target_shell::TabTargetShell>>,
    /// The per-session jails sandboxed `workspace` sessions dispatch their tools through
    /// (`docs/ft/daemon/remote-codebase-mode.md` § Workspace tool sandbox). Keyed by session id, and
    /// shared across clones so the jail a start provisioned is the one the next handler's
    /// `ExecuteTool` finds.
    workspace_sandboxes: Arc<tddy_daemon_sandbox::workspace_tool_sandbox::WorkspaceSandboxRegistry>,
    /// What builds those jails. Injected the way `host_stats` and `room_directory` are, so the
    /// dispatch, refusal and ordering contracts are testable without booting one.
    workspace_sandbox_provisioner:
        Arc<dyn tddy_daemon_sandbox::workspace_tool_sandbox::WorkspaceSandboxProvisioner>,
    /// What rebuilds one that died mid-call. Shared across clones for the same reason the registry
    /// is: "rebuilt once" is only true if every tool call of a session queues on the same gate.
    jail_relaunch: Arc<jail_relaunch::JailRelaunch>,
    /// Registry for Tasks created by tool invocations (every ExecuteTool call).
    task_registry: TaskRegistry,
    /// The relay's idle tracker, when it has one — bumped on every RPC call, here and by the
    /// families served above this crate, which hold the same one.
    rpc_activity: crate::relay_idle::RpcActivity,
    /// Who is in a room, from the room server's own listing. Agent-clone provisioning reads it to
    /// know whether a session's room already exists.
    /// [`tddy_daemon_extensions::NoRoomDirectory`] until the composition root installs an
    /// integration with [`Self::with_room_directory`].
    room_directory: Arc<dyn tddy_daemon_extensions::RoomDirectory>,
    /// Mints the access token a participant joins a room with.
    /// [`tddy_daemon_extensions::NoRoomTokens`] until [`Self::with_room_tokens`].
    room_tokens: Arc<dyn tddy_daemon_extensions::RoomTokenMinter>,
    /// How this daemon joins a room as a client. [`tddy_session_agents::agent_host_callbacks::NoRoomTransport`] until
    /// [`Self::with_room_connector`].
    room_connector: Arc<dyn tddy_session_agents::agent_host_callbacks::RoomConnector>,
    /// The delta rings of the session rooms this daemon hosts, which `StreamAgentActivityDelta`
    /// answers from. Answers "no room here" for every session until
    /// [`Self::with_session_delta_stores`].
    session_delta_stores: Arc<dyn tddy_session_activity::service::SessionDeltaStores>,
    /// Publishes to everyone in a session's room on a topic.
    /// [`tddy_daemon_extensions::NoRoomBroadcast`] until [`Self::with_room_broadcast`].
    room_broadcast: Arc<dyn tddy_daemon_extensions::RoomBroadcast>,
    /// Cadence at which a `StreamSessionAgents` subscription re-sends an unchanged roster
    /// (overridable for tests).
    roster_keepalive_interval: Duration,
    /// Per-session demo VM state — keyed by session_id.
    demo_vm_state:
        Arc<tokio::sync::Mutex<std::collections::HashMap<String, activity_hub::DemoVmHandle>>>,
    /// The per-OS-user host-session sockets this daemon serves and the tool sessions they answer
    /// (`spawn_conversation`, `github_token`). Shared with every [`LaunchSessions`] built from it.
    host_session_sockets: Arc<host_session_socket::HostSessionSockets>,
    /// The agent-tool socket of each session's OS user (`#agent-tools` 26/28): per OS user on a
    /// server daemon, the runtime's one socket on an embedded one. Shared with every
    /// [`LaunchSessions`] and `SplitSessions` built from it; the runtime installs its roster.
    agent_tool_sockets: Arc<tddy_daemon_kernel::agent_tool_sockets::AgentToolSockets>,
    /// Live pub/sub hub for agent-activity records (StreamSessionActivity) plus the PreToolUse /
    /// PostToolUse pending-call pairing state. Shared with the sandbox tool handler so both the
    /// hook path and the in-jail tool path publish through the same channel.
    agent_activity_hub: Arc<tddy_daemon_kernel::AgentActivityHub>,
    /// The live frames of every daemon-run subagent conversation. One channel per conversation, shared
    /// by the session-agents recorder that publishes into it and the activity replay that tails it.
    agent_conversation_frames: Arc<tddy_daemon_kernel::conversation_frames::ConversationFrames>,
    /// The permission prompts claude-cli hooks hold open for an orchestrator's answer: what
    /// `AwaitQuestionAnswer` waits in and `AnswerSessionPermission` delivers to (`#home-inbox` 6/8).
    pending_answers: Arc<tddy_session_activity::pending_answers::PendingAnswers>,
    /// An orchestrator's access requests waiting for the operator (`#orchestra` 6/9), shared by the
    /// tool that records them and the activity service that lists and answers them.
    path_access_requests: tddy_session_activity::path_access::PathAccessRequests,
    /// The worktree size calculator the Worktrees screen streams from and the project-home worktree
    /// tools list from. One instance per daemon: a listing that reads another calculator would not
    /// see the calculations in flight. Replaced by [`Self::with_worktree_size_calculator`] with the
    /// one the daemon's worktree service holds.
    worktree_size_calculator: Arc<tddy_worktree_service::worktrees::WorktreeSizeCalculator>,
    /// What each agent session's own conversation says its agent is doing
    /// (`docs/ft/daemon/agent-session-status.md`), which `ListSessions` reports. Beside the hub it
    /// subscribes to, and shared across clones so the seed a listing paid for is not re-read by the
    /// next one.
    session_agent_inference: Arc<crate::session_agent_inference::SessionAgentInferenceStore>,
    /// The hook-log followers of this daemon's target sessions, shared with every
    /// [`LaunchSessions`] built from it, so a start registers one and a delete stops it.
    remote_hook_followers: tddy_agent_launch::remote_hook_follower::RemoteHookFollowers,
    /// Each operator's open credential vault, where the GitHub access token their login granted is
    /// sealed — the credential the PR-status reads act with. `None` (no `auth_storage` configured)
    /// means a real login's PR status reads as *unavailable*, never as "no PR".
    credential_vaults: Option<Arc<tddy_daemon_auth::SessionVaults>>,
    /// The host's GitHub CLI, asked as a session's OS user for a **Local gh** project's identity
    /// and token. Production looks `gh` up on the spawned child's `PATH` at each call.
    github_cli: tddy_host_service::GithubCli,
    /// Reads a Coder account's deployment URL and token from its owner's vault, for a session
    /// whose target is a Coder workspace: asked at the start and again at every resume, as the
    /// caller's subject (`tddy_agent_launch::coder_target::shell_for_coder_target`).
    /// [`tddy_agent_launch::coder_target::NoCoderAccounts`] until
    /// [`Self::with_coder_credentials`].
    coder_credentials: Arc<dyn tddy_host_service::coder_workspaces::CoderCredentialSource>,
    /// This daemon's session-token signer and the verifier for every daemon's tokens — the same
    /// value `tddy_daemon_auth::build_auth_entries_with` built the RPC gate from. What mints an
    /// agent's own credential for a split or jailed-codebase session. `None` means this daemon
    /// signs nothing, and a placement that needs a minted credential is refused.
    session_tokens: Option<tddy_daemon_auth::SessionTokens>,
    /// Base of the pre-session attachment staging area; each caller's root is
    /// `{staging_base_dir}/{os_user}/`. Separate from `tddy_data_dir` so an abandoned batch is
    /// cleared by the host restart rather than living in the data dir forever. Defaults to
    /// [`crate::session_attachment_staging::default_staging_base_dir`].
    staging_base_dir: PathBuf,
    /// The per-worktree rooms this daemon hosts, keyed by the session owning each checkout
    /// (`docs/ft/daemon/session-room.md`); `DeleteSession` closes one again.
    /// [`tddy_daemon_extensions::NoSessionRooms`] until [`Self::with_session_rooms`].
    session_rooms: Arc<dyn tddy_daemon_extensions::SessionRooms>,
    /// What starts a coding-agent subagent for a conversation; `None` until
    /// [`Self::with_coding_agent_launcher`].
    coding_agent_launcher: Option<Arc<dyn tddy_coding_subagent::CodingAgentLauncher>>,
    /// The routes a headless coding agent's permission approvals are answered through; `None` until
    /// [`Self::with_approval_routes`], which refuses every approval.
    approval_routes: Option<Arc<tddy_coding_subagent::ApprovalRoutes>>,
    /// This daemon's model registry, whose assistants are selectable agents alongside the
    /// `allowed_agents` config entries. `None` means no registry is wired (a test fixture), in
    /// which case `ListAgents` reports the config entries alone.
    model_registry: Option<Arc<tddy_model_registry::ModelRegistryStore>>,
    /// The agent roster of every session this daemon facilitates
    /// (`docs/ft/daemon/session-agent-roster.md`). Shared across clones so an attach made on one
    /// handler is the roster the next handler — and every `StreamSessionAgents` subscriber — sees.
    session_agent_rosters: Arc<crate::session_agent_roster::SessionAgentRosterStore>,
    /// The checkouts this daemon asked peers to build for its sessions' remote agents. Read by
    /// every roster snapshot, so an entry reports the state of the clone actually serving it.
    session_agent_clones: Arc<crate::session_agent_clone::SessionAgentCloneStore>,
    /// The checkouts this daemon holds on *other* daemons' behalf — the other half of the same
    /// feature, and deliberately a separate map: a daemon is routinely both, and merging the two
    /// would let a clone this daemon hosts answer a question about one it commissioned.
    hosted_agent_clones: Arc<crate::session_agent_clone::HostedAgentClones>,
    /// The per-session registry of owning daemons this daemon (as the facilitating daemon) has
    /// admitted to its session rooms — the room-admission handshake (PRD § "What attach does"
    /// step 3). The admission RPC refreshes entries here; the attach path records the first admit;
    /// the detach path revokes an owning daemon when its last agent in a session goes; the
    /// session-delete path revokes every owning daemon a session admitted at once.
    session_admissions: Arc<dyn tddy_daemon_extensions::RoomAdmission>,
    /// Open conversations with roster agents, keyed by conversation id. Local entries hold a live
    /// turn loop here; remote entries hold only the routing, because the loop runs on the owning
    /// daemon.
    agent_conversations: Arc<tddy_session_agents::OpenAgentConversations>,
    /// Where this daemon publishes its session notifications
    /// (`docs/ft/daemon/session-notifications.md`). `None` means
    /// nothing is listening: publishing is skipped, and `StreamSessionNotifications` has no feed to
    /// hand a client.
    session_notification_bus: Option<Arc<crate::session_notifications::SessionNotificationBus>>,
    /// The project notification log the daemon registered on that bus, which the project-home
    /// `WaitProjectNotifications` and `ReadProjectNotifications` tools read (`#home-inbox` 7/8).
    /// `None` on a host with none installed, whose tools then refuse.
    project_notification_log:
        Option<Arc<tddy_session_activity::project_notification_log::ProjectNotificationLog>>,
    /// The project-home watch tools' store (`#activity-wake` 2/3); `None` on a host with none.
    session_watches: Option<Arc<tddy_session_activity::session_watches::SessionWatchStore>>,
    /// This host's automations (`#automations` 2/4), installed by the composition root.
    automations: Option<Arc<tddy_automations::AutomationStore>>,
    /// This host's notification relay once it starts, shared with the exec-tool handler that
    /// starts it (`n5`): the activity service asks its follow interests whether anything wants a
    /// session's `activity` events, and the relay itself starts later, on the daemon's wiring.
    notification_relay:
        Arc<std::sync::OnceLock<Arc<tddy_session_activity::notification_relay::NotificationRelay>>>,
    /// The daemon's Prometheus metrics, installed by the composition root with
    /// [`Self::with_metrics`]. `None` on a host with no `metrics:` section, whose starts are
    /// then uncounted — and on every test host, which asserts outcomes, not counters.
    metrics: Option<Arc<tddy_metrics::DaemonMetrics>>,
    /// The central watch over each project's remote trunk (`#orchestra` 5/9); `None` on a host
    /// with none.
    trunk_watching: Option<Arc<svc_trunk_watch_wiring::TrunkWatching>>,
    /// The watcher of every split session's codebase host, and the liveness it prunes by;
    /// `None` on a host whose composition installed none.
    codebase_watching: Option<Arc<svc_codebase_watch_wiring::CodebaseWatching>>,
    /// This host's own handle, installed once the top-level `Arc` exists (`runtime::build`), from
    /// which each jail's sandbox-IPC bridge is built. Weak: it is a field of the host itself.
    sandbox_rpc_bridge: Arc<std::sync::OnceLock<std::sync::Weak<DaemonSessionHost>>>,
    /// The RPC families served above this crate, installed last by the composition root with
    /// [`Self::with_rpc_families`]. `None` until then, and [`Self::rpc_families`] refuses rather
    /// than serving a room without them — see [`crate::rpc_families`], which owns it (hence
    /// `pub(crate)`).
    pub(crate) rpc_families: Option<Arc<dyn crate::rpc_families::DaemonRpcFamilies>>,
    /// Told of each started session's worktree — see [`SessionWorktreeObserver`]. `None` on a host
    /// whose embedder acts on nothing of the kind.
    worktree_observer: Option<Arc<dyn SessionWorktreeObserver>>,
    /// The daemon's one coding-agent registry, given at construction and read by every launch, gate
    /// and listing; a host with none gets `no_coding_agents()`, refusing every agent start.
    coding_agents: Arc<tddy_agent_launch::spec_launch::HostCodingAgents>,
    /// What extends a session's reach beyond this host when it is connected to — see
    /// [`tddy_daemon_extensions::SessionReach`]. [`tddy_daemon_extensions::NoSessionReach`] until
    /// the composition root installs an integration with [`Self::with_session_reach`].
    session_reach: Arc<dyn tddy_daemon_extensions::SessionReach>,
    /// What serves a session's terminal to participants outside this host — see
    /// [`tddy_daemon_extensions::TerminalExposure`]. [`tddy_daemon_extensions::NoTerminalExposure`]
    /// until the composition root installs an integration with [`Self::with_terminal_exposure`].
    terminal_exposure: Arc<dyn tddy_daemon_extensions::TerminalExposure>,
    /// How a split session's room is hosted over a checkout on another daemon, and the join its
    /// agent is spawned with — see [`tddy_daemon_extensions::SplitRoomHosting`].
    /// [`tddy_daemon_extensions::NoSplitRooms`], which refuses split placement, until the
    /// composition root installs an integration with [`Self::with_split_rooms`].
    split_rooms: Arc<dyn tddy_daemon_extensions::SplitRoomHosting>,
    /// Where a clone's `SSH_ASKPASS` helper asks for a key passphrase. `None` on a host the
    /// daemon runtime did not build.
    askpass: Option<Arc<tddy_host_service::askpass::AskpassEndpoint>>,
    /// The close running for each session (docs/ft/daemon/session-liveness.md § Closing a
    /// session): closes of different sessions run at once, a second of one session is refused.
    session_closes: Arc<svc_close_session::SessionCloses>,
    /// The one `WatchSessions` feed per OS user, shared with every [`LaunchSessions`] built
    /// from this host so a watcher on any clone follows the same feed.
    session_list_feeds: Arc<tddy_agent_launch::session_list_feed_ports::SessionListFeeds>,
}

pub use session_worktree_observer::SessionWorktreeObserver;

pub use seed_codebase::*;

pub use work_queue_parent::*;

pub use seeded_clone_guard::*;

pub use svc_resolve_tddy_tools_path::resolve_tddy_tools_path;

pub use session_acting_identity::{local_gh_github_token, project_github_token};

pub use hooks_and_urls::*;

pub use tddy_session_agents::{
    agent_host_callbacks, agent_roster, peer_session_answer, roster_replacement, seed_codebase,
    seeded_clone_guard, session_dir_lookup, svc_ensure_session_room_for_agents,
    svc_provision_agent_clone, svc_resolve_listed_worktree, svc_start_hosted_agent_clone,
    svc_turn_end_reporter,
};

pub use tddy_session_split::{
    attached_initial_prompt, service_util, split_ports, split_start,
    svc_provision_workspace_tool_sandbox, svc_resolve_tddy_tools_path, svc_resume_split_wiring,
    svc_spawn_split_agent, svc_split_context_from_codebase_host,
    svc_start_sandboxed_codebase_session,
};

pub use tddy_agent_launch::{
    claude_cli_spawn, conversation_spawn, conversation_spawn_handler, conversation_worktree_op,
    family_proto_bridge, hooks_and_urls, host_session_socket, jail_relaunch, launch_ports,
    managed_launch, session_acting_identity, session_coordinate_handlers,
    session_worktree_observer, svc_ensure_project_available_for_start,
    svc_index_workspace_worktree, svc_pr_status_for_caller, svc_relaunch_sandboxed_runner,
    svc_resume_claude_cli_session, svc_start_claude_cli_session,
    svc_start_sandboxed_claude_cli_session, svc_start_session_core, work_queue_parent,
    worktree_source,
};

mod svc_launch_delegators;

/// The host as a satellite's session-starter port (`#agent-tools 18/19`).
pub mod operator_session_starter;

mod svc_agent_host_ports;

mod svc_agent_roster_delegators;

mod svc_split_delegators;

#[cfg(test)]
pub(crate) use agent_roster::*;
/// Shared with `tddy-daemon-rpc`'s `ListSubagents`, whose rows name agents the way the roster does.
pub use agent_roster::{def_tool_names, qualified_agent_id};
/// Shared with `tddy-daemon-rpc`'s `ListSubagents`: the coding agents a daemon offers.
pub use tddy_session_agents::coding_agent::{
    agent_kind_to_wire, coding_agent_defs_for, coding_agent_record,
};

pub use svc_resolve_listed_worktree::resolvable_agent_defs;

mod terminal_bridge_impl;

/// The deadline a split session's own context read is bounded by.
///
/// In-crate rather than under `tests/` because [`DaemonSessionHost::split_context_from_codebase_host`]
/// is `pub(crate)`: the behaviour worth pinning is what *this* path does with a checkout that
/// stalls, and an integration test could only reach it by starting a whole split session against a
/// peer.
///
/// Co-located deliberately: when the codebase is on this host, the read is this daemon's own
/// filesystem work, and a filesystem can genuinely stall (a network mount, a device that stopped
/// answering). Unbounded, the split start waits for exactly as long as the stall lasts, with
/// nothing for the caller to retry and nothing for an operator to raise.
///
/// **How a read is made to stall here.** The read runs on the runtime's blocking pool, so this
/// gives the runtime exactly one blocking thread and hands it a read that does not return until the
/// assertion has been made — the same technique as
/// `tddy-session-files/tests/context_read_deadline_acceptance.rs`, and for the same reason: a slow
/// filesystem or a `sleep` would be a wall-clock race that passes or fails with the load on the
/// machine.
///
/// PRD: docs/ft/daemon/agent-context-sync.md.
#[cfg(test)]
mod split_context_from_codebase_host_tests;

#[cfg(test)]
pub(crate) use conversation_spawn::*;

pub use roster_replacement::*;

pub use placement::*;

pub use split_start::*;

mod svc_resolve_os_user;
pub use crate::connection_service::peer_session_answer::resolve_exec_tool_worktree;
/// Caller identity, shared with `tddy-daemon-rpc`'s exec-tool and PR-stack families, which must
/// authenticate a caller exactly as the host does.
pub use svc_resolve_os_user::{authorize_exec_tool_caller, resolve_os_user};

/// Where an exec tool runs on this daemon, shared with `tddy-daemon-rpc`'s exec-tool family.
pub use conversation_worktree_op::run_conversation_worktree_op;

mod local_exec_tools;
pub use local_exec_tools::LocalExecTools;

pub use tddy_session_files::svc_materialize_staged_attachment;

mod svc_shut_down_children;

mod svc_reattach_live_tmux_tabs;
pub use svc_reattach_live_tmux_tabs::{LeftTab, ReattachReport, ReattachedTab};

mod svc_terminal_ports;

mod svc_session_files_ports;

/// The daemon's half of `activity.ActivityService` — the six host answers families M and N read,
/// and the routing the daemon keeps. `#unbundle` node 7.
mod svc_activity_ports;

/// Shared with the families served in `tddy-daemon-rpc`, whose bodies bridge the same
/// wire-identical messages.
pub use family_proto_bridge::wire_same;
/// The host state `tddy-daemon-rpc`'s family handlers are built from.
mod handler_state;
// `pub` for the `conversation_worktrees` port seam the `fs_port` suite drives; every sibling
// module stays private, and nothing else under it is `pub`, so that seam is all it newly reaches.
pub mod svc_close_session;
/// The daemon's half of `session_agents.SessionAgentService` — the host capabilities family B
/// reads, and the routing the daemon keeps. `#unbundle` node 7.
mod svc_session_agent_ports;
mod svc_session_lifecycle_ports;

pub use svc_session_files_ports::PeerRoutedSessionFiles;

/// Node 7's two served surfaces, named because the local Unix socket mounts them: the bundle
/// `local_socket_server` takes is generic over the implementation each generated adapter wraps, so
/// the host that assembles it has to be able to write these two types down.
pub use svc_activity_ports::PeerRoutedActivity;
pub use svc_session_agent_ports::PeerRoutedSessionAgents;

/// The host-side RPC dispatch for a sandboxed session's `SessionChannel`: routes the roster and
/// conversation RPCs the in-jail `tddy-tools` issues (forwarded by the runner as `RpcRequest`s)
/// to this daemon's `DaemonSessionHost`. The runner's `ToolExecService` forwards
/// `StreamSessionAgents` / `OpenAgentConversation` / `PromptAgentConversation` /
/// `CancelAgentConversation` / `ReportAgentConversationState`; this handler decodes each, calls the
/// matching typed method on the
/// `Arc<DaemonSessionHost>` it holds, and returns the encoded response — unary for the two
/// unary RPCs, a server stream of encoded frames for the two streaming ones. `tonic::Status`
/// errors are carried back to the in-jail caller as a single terminal `RpcStreamFrame` with
/// `error` set, which the runner's relay turns into the `tddy_rpc::Status` the caller sees.
///
/// The reference back to the host is **weak**. `sandbox_rpc_bridge` is a field *of*
/// `DaemonSessionHost`, so a strong `Arc` here would close a cycle the host could never escape:
/// the daemon would never drop, its `WorkspaceSandboxRegistry` would never drop, and every jail
/// it holds would outlive it as an orphaned `tddy-sandbox-runner` on the host. The host owns the
/// bridge; the bridge only borrows the host.
///
/// Each jail gets its own handler, **bound to the session the jail was built for**: a
/// `ConversationWorktree` request naming any other session is refused, and the session's worktree
/// is read from the session directory the daemon itself resolved for that jail — never from an id
/// the request carries.
struct DaemonRpcHandler {
    conn: std::sync::Weak<DaemonSessionHost>,
    bound: daemon_rpc_handler::BoundJailSession,
}

impl DaemonRpcHandler {
    /// The daemon this bridge serves, or the refusal to answer with when it is gone.
    ///
    /// An upgrade that fails is not a transient condition to retry or to paper over: the daemon
    /// that owned the jail has been dropped, so there is no host left to serve the call and no
    /// safe place to serve it from instead. The caller is told so explicitly rather than handed a
    /// silent empty answer it would read as "no agents".
    fn host(&self) -> Result<Arc<DaemonSessionHost>, tddy_rpc::Status> {
        self.conn.upgrade().ok_or_else(|| {
            tddy_rpc::Status::unavailable(
                "the daemon that owns this sandboxed session has been shut down; its host RPC \
                 bridge cannot serve calls from inside the jail any more",
            )
        })
    }
}

mod daemon_rpc_handler;

mod svc_demo_vm_ports;
pub use crate::connection_service::demo_vm_service::DemoVmServiceImpl;

#[cfg(test)]
mod signal_session_unit_tests;

#[cfg(test)]
mod delete_session_unit_tests;

#[cfg(test)]
mod list_sessions_unit_tests;

#[cfg(test)]
mod report_session_status_unit_tests;

#[cfg(test)]
mod agent_activity_unit_tests;

#[cfg(test)]
mod conversation_replay_unit_tests;

/// Resuming a session must relaunch its child with the *same* coding agent and workflow recipe it
/// was originally started with — read back from the persisted `.session.yaml`. Before this,
/// `ResumeSession` hard-coded `agent: None` / `recipe: None`, so tddy-coder fell back to its
/// default agent (`claude`), turning a resumed `cursor` / `pr-stack` session into a broken
/// `claude --resume <foreign-id>` run.
#[cfg(test)]
mod resume_agent_recipe_restore_tests;

#[cfg(test)]
mod specialized_subagent_env_unit_tests;

#[cfg(test)]
mod user_socket_tests;

#[cfg(test)]
mod seeded_roster_records_unit_tests;

/// A spawned child must record its **branch** on the planned node it materializes. Without that
/// forward link the orchestrator's stack still reads "no branch anywhere", so `base_ref_for_spawn`
/// refuses every descendant — a stack wedged at its bottom node. The child session id is recorded
/// alongside it only as a fallback route back to the branch.
#[cfg(test)]
mod stack_child_link_tests;

pub use worktree_source::*;

#[cfg(test)]
mod worktree_source_tests;

#[cfg(test)]
mod sandbox_claude_passthrough_args_tests;

#[cfg(test)]
mod remote_branch_push_gating_tests;

#[cfg(test)]
mod workspace_start_request_unit_tests;

/// A seeded roster agent on a sandboxed workspace session reaches files through the **same** jail
/// the remote `ExecuteTool` callers do.
///
/// PRD: `docs/ft/daemon/remote-codebase-mode.md` § Workspace tool sandbox.
/// Changeset: `docs/dev/changesets/`, 2026-08-30 workspace tool sandbox.
///
/// Lives here rather than in `tests/workspace_tool_sandbox_acceptance.rs` because
/// [`DaemonSessionHost::local_agent_codebase_access`] is the seam under test and it is private:
/// widening it to `pub` purely so a test could call it would export an internal for no other
/// caller. This is the roster half of the dispatch contract; the remote-caller half is proven from
/// the outside, over the RPC surface.
#[cfg(test)]
mod workspace_sandbox_roster_dispatch_unit_tests;

/// A subagent conversation's call on a sandboxed workspace session reaches the jail with the root
/// the conversation rule chose: the session root until the conversation's first write, its own
/// worktree after.
#[cfg(test)]
mod conversation_worktree_jail_route_unit_tests;

pub use tddy_agent_launch::placement;
pub use tddy_daemon_kernel::daemon_hook_urls;
/// A jail whose tool channel died is rebuilt once and the call retried, and an ordinary tool
/// failure is not mistaken for one. Driven through the same private
/// [`DaemonSessionHost::local_agent_codebase_access`] seam, for the same reason.
#[cfg(test)]
mod jail_relaunch_unit_tests;
/// A conversation child runs its parent session's agent (`#agent-tools 17/19`).
#[cfg(test)]
mod stack_child_spawn_agent_tests;
/// The spawn *wiring*: a child of a planned PR must come up holding the orchestrator's documents
/// and knowing to read its boundaries when the operator starts it from the Start-session dialog,
/// and a conversation the agent spawns must commit as the account its orchestrator's owner holds.
///
/// These drive real spawns. A git worktree is cut, the daemon's own attachment materializer runs,
/// and a stub standing in for `claude` records the command line it was handed — so deleting the
/// call to [`crate::stack_doc_attachments`] fails here, which no test of that pure helper does.
#[cfg(test)]
mod stack_child_spawn_tests;
mod svc_agent_roster_wiring;
mod svc_askpass_wiring;
mod svc_conversation_worktree_wiring;
mod svc_host_builders;
mod svc_list_exec_tools_wiring;
#[cfg(test)]
mod trunk_watch_wiring_unit_tests;
pub use svc_list_exec_tools_wiring::start_choices;
mod roster_keepalive;
mod svc_automations_wiring;
mod svc_codebase_watch_wiring;
mod svc_coding_agents_wiring;
mod svc_metrics_wiring;
mod svc_pr_watch_wiring;
mod svc_project_notification_log_wiring;
mod svc_reachable_sessions;
mod svc_session_identity_wiring;
mod svc_session_watches_wiring;
mod svc_trunk_watch_wiring;
mod svc_worktree_observer_wiring;

pub use svc_codebase_watch_wiring::a_codebase_connection_watcher;
pub use svc_trunk_watch_wiring::HostLiveness;
