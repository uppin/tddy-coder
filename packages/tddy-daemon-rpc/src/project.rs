//! Family D — `project.ProjectService`.

mod add_to_host;
mod automations;
mod clone_destination;
mod coordinate_handlers;
mod coordinate_route;
mod entries;
mod fan_out;
mod git_key_settling;
mod lifecycle_listing;
mod orchestrator_defaults;
mod pending_waits;
mod ports;
mod project_sessions;
mod recreate;
mod service;
mod soft_delete;
mod update;

pub use service::{build_project_entry, ProjectServiceImpl};

use std::path::PathBuf;
use std::sync::Arc;

use tddy_daemon_kernel_api::api::peer_forwarding::CommonRoom;
use tddy_daemon_kernel_api::api::SessionUserResolver;
use tddy_daemon_kernel_api::api::UserDirs;
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_host_service_api::api::multi_host::EligibleDaemonSource;
use tddy_session_activity_api::api::session_inbox::SessionFollowing;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_spawn::spawn_worker::SpawnClient;
use tddy_spawn::supervisor_client::SpawnBackendChoice;

/// The project RPCs, holding only what they read: the caller's identity, the projects store under
/// `tddy_data_dir`, the peers a listing fans out to, and the spawn client a clone runs through.
pub struct ProjectRpcHandler {
    config: DaemonConfig,
    user_resolver: SessionUserResolver,
    tddy_data_dir: PathBuf,
    /// Where a user's sessions, projects and repositories live, as the host resolves it.
    user_dirs: Arc<dyn UserDirs>,
    /// The filesystem port every project-registry and session-directory read of the project RPCs
    /// runs through, shared with the host.
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    /// The git the project RPCs run, resolved at each use, shared with the host.
    git: tddy_git_exec_contract::GitResolver,
    /// The host's git operations; `None` refuses, by name, the work that needs them.
    host_git: crate::HostGitSlot,
    eligible_daemon_source: Arc<dyn EligibleDaemonSource>,
    clone_backend: CloneBackend,
    common_room_livekit_room: Option<CommonRoom>,
    /// The terminals and jails this daemon holds: which sessions are live, and whose agent a
    /// project delete stops.
    terminals: tddy_session_lifecycle::terminal_session_adapter::DaemonTerminalSessionStore,
    /// This host's session records, which list the sessions a project delete looks for.
    records: Arc<dyn tddy_session_activity_api::api::session_records::SessionRecords>,
    /// This host's session watches, whose pending waits the operator lists and cancels;
    /// `None` on a host with none installed.
    pub(super) session_watches: Option<Arc<dyn SessionFollowing>>,
    /// This host's automations, which the operator lists (`#automations` 4/4); `None` on a host
    /// with none installed.
    pub(super) automations:
        Option<Arc<dyn tddy_automations_api::api::host_automations::HostAutomations>>,
    /// Settles the add-project clone's SSH key, asking the caller (`#key-unlock` 5/7): the host's
    /// gate. `None` clones as before.
    pub(super) git_key_gate:
        Option<Arc<dyn tddy_worktree_service_api::api::git_key_gate::GitKeyGate>>,
}

/// Where a clone runs: the backend this daemon was started with, and the forked worker that backend
/// uses when it is not the supervisor. One field because the two are only ever read together.
struct CloneBackend {
    choice: SpawnBackendChoice,
    worker: Option<Arc<SpawnClient>>,
}

impl ProjectRpcHandler {
    /// A handler sharing `host`'s state — the same peer source, spawn client and room slot.
    #[must_use]
    pub fn from_host(host: &DaemonSessionHost) -> Self {
        Self {
            config: host.config().clone(),
            user_resolver: host.user_resolver(),
            tddy_data_dir: host.tddy_data_dir().to_path_buf(),
            user_dirs: host.user_dirs(),
            fs: host.fs(),
            git: host.git(),
            host_git: host.host_git(),
            eligible_daemon_source: host.eligible_daemon_source(),
            clone_backend: CloneBackend {
                choice: host.spawn_backend(),
                worker: host.spawn_client(),
            },
            common_room_livekit_room: host.common_room_livekit_room(),
            terminals: host.terminal_sessions(),
            records: host.session_records(),
            session_watches: host.session_watches(),
            automations: host.automations(),
            git_key_gate: host.git_key_gate(),
        }
    }
}
