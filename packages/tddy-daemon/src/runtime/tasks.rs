use crate::config::DaemonConfig;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tddy_daemon_livekit::common_room_supervisor::CommonRoomSupervisorTask;
use teloxide::prelude::Bot;
use tokio::sync::Mutex;

/// Everything a running daemon spawned that must not outlive it.
///
/// Named rather than left inline in the signal handler because a shutdown that reaches only some
/// of these is indistinguishable, from the outside, from one that reached all of them — which is
/// how the workspace jails came to be missed entirely
/// (`docs/dev/todo/2026-09-15-the-daemon-orphans-its-sandbox-children-on-shutdown.md`).
#[derive(Clone)]
pub struct DaemonChildren {
    pub(super) cli_sessions: Arc<tddy_session_lifecycle::cli_session_manager::CliSessionManager>,
    pub(super) session_host:
        Option<Arc<tddy_session_lifecycle::connection_service::DaemonSessionHost>>,
    pub(super) index_daemon: Option<crate::index_daemon::IndexDaemonRegistry>,
}

impl DaemonChildren {
    /// Stop all of them. Idempotent, so the SIGTERM path and the graceful return can both call it.
    pub async fn shut_down(&self) {
        match &self.session_host {
            // Reaches the CLI sessions *and* the workspace jails — a jail is a
            // `tddy-sandbox-runner` holding a checkout open, and the in-process registry is its
            // only holder, so a daemon that exits without this leaves it running on the host.
            Some(host) => host.shut_down_children().await,
            None => self.cli_sessions.kill_all().await,
        }
        // Stopped explicitly rather than left to `tasks.abort_all()`: aborting the reaper that
        // would have stopped it is exactly how a sandbox runner gets orphaned.
        self.shut_down_after_host().await;
    }

    /// Stop the children the session host does not own: the index daemon (`#hard-stop` 5/5 —
    /// the desktop quit finishes the host's side through `shut_down_the_rest`, then this, before
    /// it exits).
    pub async fn shut_down_after_host(&self) {
        if let Some(index_daemon) = &self.index_daemon {
            index_daemon.shutdown().await;
        }
    }
}

/// The listeners, dialers and background loops an assembled runtime needs, none of them started.
///
/// [`build`] returns them instead of spawning them so that assembling a runtime binds nothing and
/// joins nothing; the host calls [`spawn`](RuntimeTasks::spawn) once it is ready to accept traffic.
pub struct RuntimeTasks {
    pub(super) common_room: Option<CommonRoomSupervisorTask>,
    pub(super) oauth_loopback_tunnel: Option<OauthLoopbackTunnel>,
    pub(super) local_socket: Option<LocalSocketTransport>,
    pub(super) lsp_idle_reaper: Option<tddy_lsp::LspRegistry>,
    pub(super) index_daemon: Option<crate::index_daemon::IndexDaemonRegistry>,
    /// The session host, which once at startup re-attaches every tmux-wrapped tab whose tmux session
    /// outlived the last daemon (`#session-liveness` 2/4). `None` on a host that serves no sessions.
    pub(super) tmux_tab_reattach:
        Option<Arc<tddy_session_lifecycle::connection_service::DaemonSessionHost>>,
    pub(super) relay_idle_monitor: Option<(
        Arc<tddy_session_lifecycle::relay_idle::IdleTimeoutTracker>,
        tokio::sync::oneshot::Sender<()>,
    )>,
    /// Asks Telegram whether the configured bot token works, before the dispatcher starts.
    pub(super) telegram_identity_check: Option<TelegramIdentityCheck>,
    pub(super) telegram_inbound: Option<TelegramInbound>,
    /// `#keyring` 6/9's peer-join watch, when a common room and an open-vault population exist to
    /// sync over. See `credential_sync::run_publish_watch`.
    pub(super) credential_sync_publish_watch: Option<CredentialSyncPublishWatch>,
    /// The resource-history sampler (`metrics_store:`), with its sample interval. Started here
    /// like every other background loop, so `abort_all` stops it with the rest.
    pub(super) metrics_sampler: Option<(tddy_metrics_store::MetricsSampler, Duration)>,
    /// The freeze watchdog (`freeze_watchdog:`, `#hard-stop` 4/5): the session host and the
    /// config it ticks under. Started here like every other background loop; aborted on its own
    /// handle at shutdown, before the children it watches are reaped.
    pub(super) freeze_watchdog: Option<(
        Arc<tddy_session_lifecycle::connection_service::DaemonSessionHost>,
        tddy_session_lifecycle::config::FreezeWatchdogConfig,
    )>,
}

/// What `#keyring` 6/9's peer-join watch needs to run, assembled in [`build`] and started by
/// [`RuntimeTasks::spawn`] like every other background loop here.
pub(super) struct CredentialSyncPublishWatch {
    pub(super) registry: Arc<tddy_daemon_livekit::livekit_peer_discovery::CommonRoomPeerRegistry>,
    pub(super) vaults: Arc<tddy_credentials::SessionVaults>,
    pub(super) config: DaemonConfig,
    pub(super) engine: Arc<std::sync::Mutex<tddy_credential_sync::SyncEngine>>,
}

/// The OAuth loopback TCP proxy, which follows the common room across a reconnect rather than
/// belonging to any one connection — see [`tddy_daemon_livekit::oauth_loopback_tunnel::spawn_oauth_loopback_tunnel`].
pub(super) struct OauthLoopbackTunnel {
    pub(super) config: Arc<DaemonConfig>,
    pub(super) room_slot: Arc<tokio::sync::RwLock<Option<Arc<livekit::Room>>>>,
}

/// Join `livekit.common_room`, keep [`CommonRoomPeerRegistry`] in sync, and run the OAuth loopback
/// tunnel supervisor alongside — for an embedder that owns both for the lifetime of its process.
///
/// [`CommonRoomPeerRegistry`]: tddy_daemon_livekit::livekit_peer_discovery::CommonRoomPeerRegistry
///
/// The daemon itself does not use it: its discovery loop is owned by
/// [`tddy_daemon_livekit::common_room_supervisor`], which stops and restarts it when the configured room changes,
/// while the tunnel supervisor follows `room_slot` across that and so is started once. It composes
/// a loop from `tddy-daemon-livekit` with a supervisor from `tddy-daemon-auth`, and this is the
/// only crate that has both — which is why it is assembly and lives here rather than with either
/// half.
pub fn spawn_common_room_discovery_task(
    config: Arc<DaemonConfig>,
    registry: Arc<tddy_daemon_livekit::livekit_peer_discovery::CommonRoomPeerRegistry>,
    room_slot: Arc<tokio::sync::RwLock<Option<Arc<livekit::Room>>>>,
    signing_key: tddy_daemon_livekit::AdvertisedSigningKey,
    codebase_connections: Option<
        Arc<tddy_session_activity::codebase_connection::CodebaseConnectionWatcher>,
    >,
    metrics: Option<Arc<tddy_metrics::DaemonMetrics>>,
) {
    // An embedder keeps no status board, so the loop reports on one nobody reads.
    let status = tddy_daemon_extensions::IntegrationStatusBoard::new()
        .reporter(tddy_daemon_livekit::LIVEKIT_INTEGRATION_ID, "LiveKit");
    tddy_daemon_livekit::oauth_loopback_tunnel::spawn_oauth_loopback_tunnel(
        &config,
        room_slot.clone(),
    );
    tddy_daemon_livekit::livekit_peer_discovery::spawn_common_room_discovery_loop(
        config,
        registry,
        room_slot,
        signing_key,
        status,
        codebase_connections.map(|w| w as _),
        metrics.map(|metrics| metrics as _),
    );
}

/// Every family reachable on the binary's local Unix-domain socket, in one bundle.
pub(super) type BinaryLocalSocketServices = crate::local_socket_server::LocalSocketServices<
    tddy_session_lifecycle::SessionServiceImpl<
        tddy_session_lifecycle::connection_service::DaemonSessionHost,
    >,
    tddy_projects::ProjectServiceImpl<tddy_daemon_rpc::ProjectRpcHandler>,
    tddy_session_lifecycle::connection_service::DemoVmServiceImpl,
    tddy_daemon_livekit::LiveKitServiceImpl,
    tddy_host_service::HostServiceImpl,
    tddy_worktree_service::WorktreeServiceImpl,
    tddy_terminal_rpc::TerminalSessionServiceImpl,
    tddy_session_lifecycle::connection_service::PeerRoutedSessionAgents,
    tddy_session_lifecycle::connection_service::PeerRoutedActivity,
    tddy_discovery::CatalogServiceImpl<tddy_daemon_rpc::CatalogRpcHandler>,
    tddy_tool_engine::ExecToolServiceImpl<tddy_daemon_rpc::ExecToolRpcHandler>,
    tddy_session_lifecycle::work_queue_rpc::WorkQueueServiceImpl<
        tddy_daemon_rpc::WorkQueueRpcHandler,
    >,
>;

/// The local Unix-domain-socket `ConnectionService` transport (SO_PEERCRED peer-trust plus
/// `MintLocalToken`). Only the binary host serves it — the socket path is per-daemon, and a
/// systemd-activated listener is addressed to the binary's pid.
pub(super) struct LocalSocketTransport {
    pub(super) socket_path: PathBuf,
    /// The daemon's metrics, when the runtime built a registry — the calls this listener serves
    /// are counted under the `local` listener only then.
    pub(super) metrics: Option<Arc<tddy_metrics::DaemonMetrics>>,
    /// Node 1 added hosts and worktrees, node 6 the terminal family and node 7 the session-agent
    /// and activity families; node 8 catalog, exec tools and PR stack. A caller that reached a
    /// method here before its split must go on reaching it here after. Adapters are generated by
    /// `tddy-codegen`, not hand-written.
    pub(super) services: BinaryLocalSocketServices,
}

/// The Telegram bot's inbound dispatcher: the buttons an operator presses in a chat.
pub(super) struct TelegramInbound {
    pub(super) bot: Bot,
    pub(super) harness: Arc<
        Mutex<
            tddy_telegram_control::telegram_session_control::TelegramSessionControlHarness<
                tddy_telegram::TeloxideSender,
            >,
        >,
    >,
    /// The coding agents the harness offers: the registry it was built with, kept so the runtime
    /// can show which registry Telegram serves (`RuntimeTasks::telegram_coding_agents`).
    pub(super) coding_agents: Arc<tddy_coding_agent_specs::CodingAgentRegistry>,
}

impl TelegramInbound {
    /// Serve the buttons an operator presses until the dispatcher stops.
    async fn run(self) {
        if let Err(e) =
            tddy_telegram_control::telegram_bot::run_telegram_bot(self.bot, self.harness).await
        {
            log::warn!(
                target: "tddy_daemon::telegram_bot",
                "inbound dispatcher ended: {e:#}"
            );
        }
    }
}

/// The bot's `getMe`, reported on Telegram's status-board entry with the token redacted from any
/// error.
pub(super) struct TelegramIdentityCheck {
    bot: Bot,
    status: tddy_daemon_extensions::IntegrationReporter,
    bot_token: String,
}

impl TelegramIdentityCheck {
    pub(super) fn new(
        bot: Bot,
        status: tddy_daemon_extensions::IntegrationReporter,
        bot_token: &str,
    ) -> Self {
        Self {
            bot,
            status,
            bot_token: bot_token.to_string(),
        }
    }

    async fn run(self) {
        tddy_telegram::status::report_bot_identity(
            &tddy_telegram::status::TeloxideBotIdentity::new(self.bot),
            &self.status,
            &self.bot_token,
        )
        .await;
    }
}

/// The Telegram bot's task, when a bot is configured: its identity check, then its inbound
/// dispatcher.
///
/// The identity check runs first, so the board says whether the token works before the
/// dispatcher's long poll starts failing on a bad one. It runs for a bot whose inbound control is
/// unavailable too: its notifications still go out on the same token.
fn spawn_telegram(
    identity_check: Option<TelegramIdentityCheck>,
    inbound: Option<TelegramInbound>,
) -> Option<tokio::task::JoinHandle<()>> {
    if identity_check.is_none() && inbound.is_none() {
        return None;
    }
    Some(tokio::spawn(async move {
        if let Some(check) = identity_check {
            check.run().await;
        }
        if let Some(inbound) = inbound {
            inbound.run().await;
        }
    }))
}

/// The tasks a host started, so it can stop them when its server is done.
pub struct RuntimeTaskHandles {
    handles: Vec<tokio::task::JoinHandle<()>>,
    freeze_watchdog: Option<tokio::task::JoinHandle<()>>,
}

impl RuntimeTaskHandles {
    /// Abort every task this runtime started.
    pub fn abort_all(&self) {
        for handle in &self.handles {
            handle.abort();
        }
        self.abort_freeze_watchdog();
    }

    /// Abort the freeze watchdog before the children it watches are reaped: a tick racing
    /// `shut_down_children` would observe sessions mid-reap and capture agents the shutdown is
    /// already terminating.
    pub fn abort_freeze_watchdog(&self) {
        if let Some(watchdog) = &self.freeze_watchdog {
            watchdog.abort();
        }
    }
}

impl RuntimeTasks {
    /// The coding-agent registry Telegram's CLI starts offer, when a bot with inbound session
    /// control is configured: the daemon's one registry, the very instance its session host
    /// launches from.
    #[must_use]
    pub fn telegram_coding_agents(
        &self,
    ) -> Option<&Arc<tddy_coding_agent_specs::CodingAgentRegistry>> {
        self.telegram_inbound
            .as_ref()
            .map(|inbound| &inbound.coding_agents)
    }

    /// Start every listener, dialer and background loop this runtime needs. Must be called from
    /// within the host's async runtime.
    pub fn spawn(self) -> RuntimeTaskHandles {
        let mut handles = Vec::new();
        handles.extend(self.oauth_loopback_tunnel.and_then(spawn_oauth_loopback));
        handles.extend(self.lsp_idle_reaper.map(spawn_lsp_idle_reaper));
        handles.extend(self.index_daemon.map(spawn_index_daemon_reaper));
        handles.extend(self.tmux_tab_reattach.map(spawn_tmux_tab_reattach));
        handles.extend(self.local_socket.map(spawn_local_socket_server));
        handles.extend(self.relay_idle_monitor.map(spawn_relay_idle_monitor));
        handles.extend(
            self.credential_sync_publish_watch
                .map(spawn_credential_sync_publish_watch),
        );
        handles.extend(
            self.metrics_sampler
                .map(|(sampler, interval)| tokio::spawn(sampler.run(interval))),
        );
        let freeze_watchdog = self.freeze_watchdog.and_then(|(host, config)| {
            tddy_session_lifecycle::connection_service::svc_freeze_watchdog::spawn_freeze_watchdog(
                host,
                &config,
                Arc::new(tddy_metrics::OsProcesses),
            )
        });
        handles.extend(spawn_telegram(
            self.telegram_identity_check,
            self.telegram_inbound,
        ));
        // The common-room connection, from now until the daemon's roster is dropped: it joins the
        // configured room and rejoins whenever `daemon_config.DaemonConfigService` names another.
        handles.extend(
            self.common_room
                .map(|supervisor| tokio::spawn(supervisor.run())),
        );
        handles.push(tokio::spawn(
            tddy_worktree_service::bazel_cache::collect_periodically(),
        ));
        RuntimeTaskHandles {
            handles,
            freeze_watchdog,
        }
    }
}

fn spawn_oauth_loopback(tunnel: OauthLoopbackTunnel) -> Option<tokio::task::JoinHandle<()>> {
    tddy_daemon_livekit::oauth_loopback_tunnel::spawn_oauth_loopback_tunnel(
        &tunnel.config,
        tunnel.room_slot,
    )
}

fn spawn_lsp_idle_reaper(reaper: tddy_lsp::LspRegistry) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(60));
        ticker.tick().await; // consume the immediate first tick
        loop {
            ticker.tick().await;
            reaper.reap_idle().await;
        }
    })
}

/// The index daemon's idle reaper, on the same 60-second cadence as the LSP one. It only ever
/// *stops* a process: starting one is a caller's doing, and a daemon that indexed on a timer would
/// hold a multi-gigabyte rust-analyzer for a host nobody was restructuring.
fn spawn_index_daemon_reaper(
    index_daemon: crate::index_daemon::IndexDaemonRegistry,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(60));
        ticker.tick().await; // consume the immediate first tick
        loop {
            ticker.tick().await;
            index_daemon.reap_idle().await;
        }
    })
}

/// A tmux agent outlives its daemon; without this its session stays inactive until someone opens
/// its terminal. Runs once, after the host has bound the agent-tool sockets its agents report over
/// (`#session-liveness` 2/4).
fn spawn_tmux_tab_reattach(
    host: Arc<tddy_session_lifecycle::connection_service::DaemonSessionHost>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        host.reattach_live_tmux_tabs().await;
    })
}

fn spawn_local_socket_server(local_socket: LocalSocketTransport) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let shutdown = async {
            let mut term =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).ok();
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = async {
                    match term.as_mut() {
                        Some(s) => { s.recv().await; }
                        None => std::future::pending::<()>().await,
                    }
                } => {}
            }
        };
        if let Err(e) = crate::local_socket_server::serve_connection_uds(
            &local_socket.socket_path,
            local_socket.services,
            local_socket.metrics,
            shutdown,
        )
        .await
        {
            log::error!(
                target: "tddy_daemon::local_socket_server",
                "local socket server exited with error: {e:#}"
            );
        }
    })
}

fn spawn_relay_idle_monitor(
    (tracker, trigger): (
        Arc<tddy_session_lifecycle::relay_idle::IdleTimeoutTracker>,
        tokio::sync::oneshot::Sender<()>,
    ),
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let check_interval = Duration::from_secs(30);
        loop {
            tokio::time::sleep(check_interval).await;
            if tracker.should_shutdown() {
                log::info!("relay daemon: idle timeout expired — triggering graceful shutdown");
                let _ = trigger.send(());
                return;
            }
        }
    })
}

fn spawn_credential_sync_publish_watch(
    watch: CredentialSyncPublishWatch,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(crate::credential_sync::run_publish_watch(
        watch.registry,
        watch.vaults,
        watch.config,
        watch.engine,
    ))
}
