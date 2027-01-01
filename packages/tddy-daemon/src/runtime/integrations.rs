//! The registries, plugins and optional integrations `build` assembles once the identity is known:
//! the common room handle, the shared session managers, LiveKit's ports, Telegram and relay mode.

use super::identity::Keys;
use super::telegram_wiring::build_telegram;
use super::*;
use tddy_daemon_kernel::SessionUserResolver;
use tddy_daemon_livekit::common_room_supervisor::SupervisedCommonRoom;
use tddy_daemon_livekit::session_admission_service::SessionAdmissionRegistry;
use tddy_daemon_livekit::session_room::SessionRoomRegistry;
use tddy_git_exec_contract::GitProgram;
use tddy_session_lifecycle::cli_session_manager::CliSessionManager;
use tddy_telegram_control::telegram_session_subscriber::TelegramDaemonHooks;

/// The handles the whole daemon shares: one of each, however many services hold it.
pub(super) struct Registries {
    pub(super) common_room: Arc<SupervisedCommonRoom>,
    pub(super) config_service_authenticator:
        tddy_service_interface::token_minting::SessionTokenAuthenticator,
    pub(super) shared_cli_manager: Arc<CliSessionManager>,
    /// The daemon's one shared task registry — the same one the session manager holds.
    pub(super) task_registry: tddy_task::TaskRegistry,
    pub(super) shared_session_rooms: Arc<SessionRoomRegistry>,
    pub(super) shared_session_admissions: Arc<SessionAdmissionRegistry>,
    /// The daemon's generic session start as a satellite's port: handed to Telegram, which is built
    /// before the host, and bound to the host once it exists (`install_session_host`).
    pub(super) session_starter: Arc<tddy_daemon_extensions::LateBoundSessionStarter>,
    /// The sessions the daemon holds a live agent for — terminals and sandboxed runners — as a
    /// port for surfaces built before the host (Telegram, remote git); bound in
    /// `install_session_host`.
    pub(super) held_sessions: Arc<tddy_daemon_kernel::live_sessions::LateBoundHeldSessions>,
}

impl Registries {
    pub(super) fn open(
        git: &GitProgram,
        config: &DaemonConfig,
        user_resolver: &SessionUserResolver,
        tddy_data_dir: &std::path::Path,
        metrics: Option<Arc<tddy_metrics::DaemonMetrics>>,
        open_rooms: Arc<tddy_daemon_livekit::connection_counters::OpenRooms>,
    ) -> Self {
        // The handle the config service reconfigures the LiveKit connection through. Built before the
        // roster because the roster holds it; the connection it supervises is assembled at the end,
        // once there is a roster to serve on the room.
        let common_room = Arc::new(SupervisedCommonRoom::new(config.livekit.as_ref()));
        // The rule that admits a caller to every other gated daemon RPC — the token verifies and
        // its login is mapped in this daemon's `users:` — applied to the one that reads and writes
        // the daemon's own LiveKit credentials.
        let config_service_authenticator = tddy_daemon_auth::mapped_login_authenticator(
            user_resolver,
            config.users.clone(),
            DaemonConfigServiceServer::<DaemonConfigServiceImpl>::NAME,
        );

        // Create one shared CliSessionManager — injected into both the Telegram spawn path and
        // DaemonSessionHost so that Telegram-launched sessions are attachable via the terminal RPCs.
        // Its task registry is the daemon's one shared registry; kept tasks live under the data
        // directory and are restored by the runtime mount (`restore_kept`).
        let task_registry = tddy_task::TaskRegistry::new().with_store(Arc::new(
            tddy_task::TaskStore::new(Arc::new(tddy_fs::DiskFs), tddy_data_dir.join("tasks")),
        ));
        // The task source behind session actions: fresh registries from this process, one per
        // session dir, so `wait` / `stop` reuse the one `start` spawned the job on.
        tddy_core::session_actions::runtime::set_tasks_factory(std::sync::Arc::new(
            tddy_task::TaskRegistryFactory,
        ));
        tddy_core::session_actions::runtime::set_action_runtime(std::sync::Arc::new(
            tddy_actions::ProcessRuntime,
        ));
        // What the sessions' relays answer `list-actions` and `invoke-action` with.
        tddy_core::toolcall::register_session_action_engine(std::sync::Arc::new(
            tddy_core::session_actions::FsSessionActionEngine::new(std::sync::Arc::new(
                tddy_fs::DiskFs,
            )),
        ));
        let shared_cli_manager = Arc::new(
            tddy_session_lifecycle::cli_session_manager::CliSessionManager::with_tasks(
                std::sync::Arc::new(tddy_fs::DiskFs),
                Arc::new(task_registry.clone()),
            ),
        );

        // One registry of hosted session rooms for the whole daemon: `StartSession` opens rooms in it
        // and both deletion paths — the `DeleteSession` RPC and Telegram's Delete button — close them
        // there. Two registries would mean a room only one of them could ever stop hosting.
        // Counted on the daemon's metrics when it built a registry: publish failures and the
        // rooms this daemon holds.
        // What a hosted room measures its checkout with, behind the worktree api's port.
        let room_git = Arc::new(tddy_worktree_service::host_worktrees::GitHostWorktrees);
        let shared_session_rooms = match metrics {
            Some(metrics) => Arc::new(
                tddy_daemon_livekit::session_room::SessionRoomRegistry::new(
                    git.clone(),
                    std::sync::Arc::new(tddy_fs::DiskFs),
                    room_git,
                )
                .with_metrics(metrics, open_rooms),
            ),
            None => Arc::new(tddy_daemon_livekit::session_room::SessionRoomRegistry::new(
                git.clone(),
                std::sync::Arc::new(tddy_fs::DiskFs),
                room_git,
            )),
        };
        // The owning daemons admitted to those rooms: the host records the first admit, the admission
        // service served on the common room refreshes it, and the delete paths revoke against the same
        // set.
        let shared_session_admissions = Arc::new(
            tddy_daemon_livekit::session_admission_service::SessionAdmissionRegistry::new(),
        );
        Self {
            common_room,
            config_service_authenticator,
            shared_cli_manager,
            // The concrete registry itself, for what only it does — restoring the kept tasks of
            // the last run — and for the wiring that hands it on as the port.
            task_registry,
            shared_session_rooms,
            shared_session_admissions,
            session_starter: Arc::new(tddy_daemon_extensions::LateBoundSessionStarter::new()),
            held_sessions: Arc::new(
                tddy_daemon_kernel::live_sessions::LateBoundHeldSessions::new(),
            ),
        }
    }
}

/// What each optional integration reports about itself, and the LiveKit plugin behind the ports.
pub(super) struct Plugins {
    pub(super) integration_board: Arc<tddy_daemon_extensions::IntegrationStatusBoard>,
    pub(super) livekit_status: tddy_daemon_extensions::IntegrationReporter,
    /// Telegram's entry: what the `telegram:` block says at start, then the bot's identity check
    /// and every send the hooks make.
    pub(super) telegram_status: tddy_daemon_extensions::IntegrationReporter,
    pub(super) livekit_reach: Arc<tddy_daemon_livekit::LiveKitSessionReach>,
    pub(super) terminal_exposure: Arc<dyn tddy_daemon_extensions::TerminalExposure>,
    pub(super) split_rooms: Arc<dyn tddy_daemon_extensions::SplitRoomHosting>,
}

impl Plugins {
    pub(super) fn open(
        config: &DaemonConfig,
        shared_session_rooms: &Arc<SessionRoomRegistry>,
        room_tokens: &Arc<dyn tddy_daemon_extensions::RoomTokenMinter>,
    ) -> Self {
        // What each optional integration reports about itself, read by `GetIntegrationStatus`; and the
        // LiveKit plugin behind the session host's `SessionReach` port. The plugin shares the host's
        // room registry so the rooms it opens are the ones deletion closes.
        let integration_board = tddy_daemon_extensions::IntegrationStatusBoard::new();
        // One reporter, cloned to the discovery loop below: both report into the same board entry.
        let livekit_status =
            integration_board.reporter(tddy_daemon_livekit::LIVEKIT_INTEGRATION_ID, "LiveKit");
        let telegram_status =
            integration_board.reporter(tddy_telegram::status::TELEGRAM_INTEGRATION_ID, "Telegram");
        // Reported whatever the block says: an enabled block with no token starts no bot, and this
        // entry is the only place an operator is told why.
        telegram_status.report(tddy_telegram::status::configured_state(
            config.telegram.as_ref(),
        ));
        // GitHub sign-in's entry, said once at wiring: what the `github:` block alone implies —
        // sign-in off, the provider registered, or a block that names neither.
        integration_board
            .reporter(tddy_daemon_auth::GITHUB_INTEGRATION_ID, "GitHub sign-in")
            .report(tddy_daemon_auth::github_sign_in_state(config));
        let livekit_reach = tddy_daemon_livekit::LiveKitSessionReach::new(
            config.clone(),
            Arc::clone(shared_session_rooms),
            livekit_status.clone(),
        );

        // The LiveKit plugin behind the `TerminalExposure` port, shared by the session host and the
        // Telegram start that announces its terminal's room at once. Without credentials there is
        // nothing to join, and the port's null object says so.
        let terminal_exposure: Arc<dyn tddy_daemon_extensions::TerminalExposure> =
            match tddy_daemon_livekit::terminal_exposure::LiveKitTerminalExposure::from_config(
                config,
            ) {
                Some(exposure) => exposure,
                None => Arc::new(tddy_daemon_extensions::NoTerminalExposure),
            };

        let split_rooms = split_room_hosting(
            config,
            Arc::clone(shared_session_rooms),
            Arc::clone(room_tokens),
        );
        Self {
            integration_board,
            livekit_status,
            telegram_status,
            livekit_reach,
            terminal_exposure,
            split_rooms,
        }
    }
}

/// A configured Telegram bot: its hooks, its identity check, its inbound dispatcher and the
/// lifecycle chat.
pub(super) struct Telegram {
    pub(super) hooks: Option<Arc<TelegramDaemonHooks>>,
    pub(super) identity_check: Option<crate::runtime::tasks::TelegramIdentityCheck>,
    pub(super) inbound: Option<crate::runtime::tasks::TelegramInbound>,
    pub(super) lifecycle: Option<(DaemonConfig, Arc<dyn TelegramSender + Send + Sync>)>,
}

impl Telegram {
    pub(super) fn open(
        config: &DaemonConfig,
        options: &RuntimeOptions,
        keys: &Keys,
        registries: &Registries,
        plugins: &Plugins,
        coding_agents: Arc<tddy_coding_agent_specs::CodingAgentRegistry>,
    ) -> Self {
        let telegram = build_telegram(
            config,
            &keys.tddy_data_dir,
            options,
            registries,
            plugins,
            coding_agents,
        );
        let telegram_hooks = telegram.hooks;
        let lifecycle_telegram = telegram_hooks.as_ref().map(|h| {
            (
                config.clone(),
                h.sender.clone() as Arc<dyn TelegramSender + Send + Sync>,
            )
        });
        Self {
            hooks: telegram_hooks,
            identity_check: telegram.identity_check,
            inbound: telegram.inbound,
            lifecycle: lifecycle_telegram,
        }
    }
}

/// Relay mode: an idle tracker the RPC surface touches, plus the channel its monitor fires.
pub(super) struct RelayIdle {
    pub(super) idle_tracker: Option<Arc<tddy_session_lifecycle::relay_idle::IdleTimeoutTracker>>,
    pub(super) relay_idle_monitor: Option<(
        Arc<tddy_session_lifecycle::relay_idle::IdleTimeoutTracker>,
        tokio::sync::oneshot::Sender<()>,
    )>,
    pub(super) relay_shutdown: Option<tokio::sync::oneshot::Receiver<()>>,
}

impl RelayIdle {
    pub(super) fn open(options: &RuntimeOptions) -> Self {
        // Relay mode: an idle tracker the RPC surface touches, plus the channel its monitor fires.
        let (idle_tracker, relay_idle_monitor, relay_shutdown) = match options.relay_idle_timeout {
            Some(timeout) => {
                let tracker = Arc::new(
                    tddy_session_lifecycle::relay_idle::IdleTimeoutTracker::new(timeout),
                );
                let (tx, rx) = tokio::sync::oneshot::channel::<()>();
                (Some(Arc::clone(&tracker)), Some((tracker, tx)), Some(rx))
            }
            None => (None, None, None),
        };
        Self {
            idle_tracker,
            relay_idle_monitor,
            relay_shutdown,
        }
    }
}
