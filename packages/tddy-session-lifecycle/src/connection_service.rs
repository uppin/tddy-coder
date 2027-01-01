//! ConnectionService implementation for daemon session/tool management.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crate::cli_session_manager::CliSessionManager;
use crate::config::DaemonConfig;
use tddy_spawn::spawn_worker;
use tddy_task_api::api::Tasks;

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
use tddy_service_interface::proto::exec_tools::ExecuteToolRequest;
#[cfg(test)]
use tddy_service_interface::proto::session::SessionService as SessionServiceTrait;
#[cfg(test)]
use tddy_service_interface::proto::session::{SessionAttachment, SplitAgentPlacement};
#[cfg(test)]
use tddy_service_interface::proto::session::{Signal, SignalSessionRequest, StartSessionRequest};

#[cfg(test)]
pub(crate) use service_util::*;
/// The deadlines every clone and supervised spawn runs under — shared with the project handlers in
/// `tddy-daemon-rpc`, which clone repositories the way session starts do.
pub use service_util::{await_supervised_with_timeout, spawn_blocking_with_timeout};

/// Stream adapter backed by an unbounded mpsc channel carrying `Result<T, Status>` items — used for
/// server-streaming RPCs (e.g. `StreamExecuteTool`) whose frames may carry a mid-stream status. The
/// one definition is the worktree service's interface; this path stays for the callers that name it
/// here.
pub use tddy_worktree_service_api::api::stream::MpscResultStream;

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

use self::svc_host_groups::{HostInstalls, HostPorts, HostRegistries};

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
    /// The per-session jails sandboxed `workspace` sessions dispatch their tools through
    /// (`docs/ft/daemon/remote-codebase-mode.md` § Workspace tool sandbox). Keyed by session id, and
    /// shared across clones so the jail a start provisioned is the one the next handler's
    /// `ExecuteTool` finds.
    workspace_sandboxes: Arc<tddy_daemon_sandbox::workspace_tool_sandbox::WorkspaceSandboxRegistry>,
    /// What builds those jails. Injected the way `host_stats` and `room_directory` are, so the
    /// dispatch, refusal and ordering contracts are testable without booting one.
    workspace_sandbox_provisioner: Arc<dyn tddy_daemon_sandbox::api::WorkspaceSandboxProvisioner>,
    /// The sandbox's host effects: the materialiser, probe and context-dir builder every jail
    /// this host spawns is built and spawned with. Injected by the composition root.
    sandbox_ports: tddy_sandbox_api::api::SandboxPorts,
    /// Registry for Tasks created by tool invocations (every ExecuteTool call).
    task_registry: Arc<dyn Tasks>,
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
    /// The worktree size calculator the Worktrees screen streams from and the project-home worktree
    /// tools list from. One instance per daemon: a listing that reads another calculator would not
    /// see the calculations in flight. Installed by [`Self::with_worktree_size_calculator`] with
    /// the one the daemon's worktree service holds; `None` refuses the worktree listings.
    worktree_size_calculator:
        Option<Arc<dyn tddy_worktree_service_api::api::host_worktrees::ProjectWorktreeSizes>>,
    /// The host's GitHub CLI, asked as a session's OS user for a **Local gh** project's identity
    /// and token. Production looks `gh` up on the spawned child's `PATH` at each call.
    github_cli: tddy_host_service::GithubCli,
    /// Base of the pre-session attachment staging area; each caller's root is
    /// `{staging_base_dir}/{os_user}/`. Separate from `tddy_data_dir` so an abandoned batch is
    /// cleared by the host restart rather than living in the data dir forever. Defaults to
    /// [`crate::session_attachment_staging::default_staging_base_dir`].
    staging_base_dir: PathBuf,
    /// The agent roster of every session this daemon facilitates
    /// (`docs/ft/daemon/session-agent-roster.md`). Shared across clones so an attach made on one
    /// handler is the roster the next handler — and every `StreamSessionAgents` subscriber — sees.
    session_agent_rosters: Arc<crate::session_agent_roster::SessionAgentRosterStore>,
    /// The checkouts this daemon asked peers to build for its sessions' remote agents. Read by
    /// every roster snapshot, so an entry reports the state of the clone actually serving it.
    session_agent_clones: Arc<crate::session_agent_clone::SessionAgentCloneStore>,
    /// The daemon's one coding-agent registry, given at construction and read by every launch, gate
    /// and listing; a host with none gets `no_coding_agents()`, refusing every agent start.
    coding_agents: Arc<tddy_agent_launch::spec_launch::HostCodingAgents>,
    /// The ports every host starts unwired, each replaced by the composition root's `with_*`
    /// (`svc_host_groups::HostPorts`).
    ports: HostPorts,
    /// The slots the composition root installs one at a time, each `None` until its `with_*`
    /// (`svc_host_groups::HostInstalls`).
    pub(crate) installs: HostInstalls,
    /// The fresh in-memory stores a host starts with, shared across its clones
    /// (`svc_host_groups::HostRegistries`).
    registries: HostRegistries,
    /// The filesystem port every session-directory, changeset and agent-record read of this
    /// daemon runs through: built once by the wiring that started the daemon and shared with the
    /// RPC families served above this host through [`Self::fs`].
    pub(crate) fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

impl DaemonSessionHost {
    /// The filesystem port every session-directory, changeset and agent-record read of this
    /// daemon runs through, as [`Self::fs`].
    pub fn fs(&self) -> std::sync::Arc<dyn tddy_fs_contract::Fs> {
        std::sync::Arc::clone(&self.fs)
    }
}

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
    as_user_project_git, attached_initial_prompt, service_util, split_ports, split_start,
    svc_provision_workspace_tool_sandbox, svc_resolve_tddy_tools_path, svc_resume_split_wiring,
    svc_spawn_split_agent, svc_split_context_from_codebase_host,
    svc_start_sandboxed_codebase_session, worktree_cut,
};

pub use tddy_agent_launch::{
    claude_cli_spawn, conversation_spawn, conversation_spawn_handler, conversation_worktree_op,
    family_proto_bridge, hooks_and_urls, host_session_socket, jail_relaunch, launch_ports,
    managed_launch, project_cloner, session_acting_identity, session_coordinate_handlers,
    svc_ensure_project_available_for_start, svc_index_workspace_worktree, svc_pr_status_for_caller,
    svc_relaunch_sandboxed_runner, svc_resume_claude_cli_session, svc_start_claude_cli_session,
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

pub mod svc_shutdown_terminations;

pub mod svc_freeze_watchdog;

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
mod handler_state;
pub use handler_state::git_resolver;
/// The host state `tddy-daemon-rpc`'s family handlers are built from.
/// The host's constant field groups, regrouped out of the struct above.
mod svc_host_groups;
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
/// A jail whose tool channel died is rebuilt once and the call retried, and an ordinary tool
/// failure is not mistaken for one. Driven through the same private
/// [`DaemonSessionHost::local_agent_codebase_access`] seam, for the same reason.
#[cfg(test)]
mod jail_relaunch_unit_tests;
#[cfg(test)]
mod local_exec_tools_user_shell_unit_tests;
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
mod svc_agent_capture_wiring;
mod svc_agent_roster_wiring;
mod svc_artifact_manifest_wiring;
mod svc_askpass_wiring;
mod svc_conversation_worktree_wiring;
mod svc_host_builders;
mod svc_launch_scripts_wiring;
mod svc_list_exec_tools_wiring;
#[cfg(test)]
mod trunk_watch_wiring_unit_tests;
pub use svc_list_exec_tools_wiring::start_choices;
mod roster_keepalive;
mod svc_automations_wiring;
mod svc_codebase_watch_wiring;
mod svc_coding_agents_wiring;
mod svc_git_key_gate_wiring;
mod svc_metrics_store_wiring;
mod svc_metrics_wiring;
mod svc_pr_watch_wiring;
mod svc_project_notification_log_wiring;
mod svc_reachable_sessions;
mod svc_semantic_index_wiring;
mod svc_session_identity_wiring;
mod svc_session_vault_settle_wiring;
mod svc_session_watches_wiring;
mod svc_trunk_watch_wiring;

pub use svc_codebase_watch_wiring::a_codebase_connection_watcher;
pub use svc_trunk_watch_wiring::{HostLiveness, TrunkGithub};
