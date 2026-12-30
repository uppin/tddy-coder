//! The state `runtime::build` threads through its stages: the identity it resolved, the registries
//! and plugins it assembled, and the tasks it hands back unstarted.

use super::identity::Identity;
use super::integrations::{Plugins, Registries, RelayIdle, Telegram};
use super::*;
use tddy_daemon_livekit::livekit_peer_discovery::CommonRoomPeerRegistry;
use tddy_git_exec_contract::GitProgram;
use tddy_telegram_control::telegram_session_subscriber::TelegramDaemonHooks;

/// The registry and room slot `#keyring` 6/9's sync engine is built over.
pub(super) type CredentialSyncRoom = (
    Arc<CommonRoomPeerRegistry>,
    Arc<tokio::sync::RwLock<Option<Arc<livekit::Room>>>>,
);

// TODO(restructure-engine): hand-written (D1) — the context struct that lets `build`'s groups
// extract into methods that stay within the five-parameter limit.
pub(super) struct BuildContext {
    /// The git this daemon runs, resolved once by `runtime::build`.
    pub(super) git: GitProgram,
    pub(super) config: DaemonConfig,
    pub(super) options: RuntimeOptions,
    pub(super) identity: Identity,
    pub(super) registries: Registries,
    pub(super) plugins: Plugins,
    /// The daemon's one coding-agent registry, loaded by `runtime::build` before this context
    /// exists: what Telegram, the reserved-ids step and the session host all read.
    pub(super) coding_agents: Arc<tddy_agent_launch::spec_launch::HostCodingAgents>,
    pub(super) telegram_hooks: Option<Arc<TelegramDaemonHooks>>,
    pub(super) lifecycle_telegram: Option<(DaemonConfig, Arc<dyn TelegramSender + Send + Sync>)>,
    pub(super) idle_tracker: Option<Arc<tddy_session_lifecycle::relay_idle::IdleTimeoutTracker>>,
    pub(super) relay_shutdown: Option<tokio::sync::oneshot::Receiver<()>>,
    /// The peer-discovery handles the roster is built from, when this daemon assembles discovery at
    /// all. The common-room supervisor reconnects *these*, so the roster keeps pointing at the
    /// registry and room slot it was built with.
    pub(super) peer_discovery: Option<PeerDiscoveryHandles>,
    /// The same registry and room slot, captured for `#keyring` 6/9's sync engine — which needs a
    /// room to sync over regardless of whether `keyring.group_secret` is set (see
    /// `credential_sync`'s module doc). `None` whenever `peer_discovery` is, since there is nothing
    /// to sync over without a common room.
    pub(super) credential_sync_room: Option<CredentialSyncRoom>,
    /// The index daemon this runtime manages, so the host can stop it. Assembled below, inside the
    /// branch that has the task registry to run it on.
    pub(super) index_daemon_registry: Option<crate::index_daemon::IndexDaemonRegistry>,
    /// The languages the index daemon routes — the registry it builds for itself — which the
    /// session level asks whether a worktree has an index (`#reshape` extension-language-server,
    /// R7): an extension-only worktree whose language has a configured server has one.
    pub(super) index_supports: Arc<tddy_daemon_rpc::code_navigation::SupportRegistry>,
    /// The session host, so the runtime's own host can reach the children it holds at shutdown —
    /// notably the workspace jails, each a `tddy-sandbox-runner` process nothing else would stop
    /// (`docs/dev/todo/2026-09-15-the-daemon-orphans-its-sandbox-children-on-shutdown.md`). `None`
    /// for a daemon built without authentication, which hosts no sessions to have children.
    pub(super) session_host:
        Option<Arc<tddy_session_lifecycle::connection_service::DaemonSessionHost>>,
    /// The agent-tool sockets the session host tells every session about (`#agent-tools` 26/28),
    /// placed as this host is: per OS user on the binary, the one runtime socket when embedded. The
    /// finished roster is installed on it by [`Self::serve_common_room`].
    pub(super) agent_tool_sockets: Arc<tddy_daemon_kernel::agent_tool_sockets::AgentToolSockets>,
    /// The daemon's Prometheus metrics — one registry for this runtime, `None` when no `metrics:`
    /// section asked for a listener. Built here so the serving path and the session host share it.
    pub(super) metrics: Option<Arc<tddy_metrics::DaemonMetrics>>,
    /// The one open-rooms counter this runtime counts every LiveKit room it holds in, shared by
    /// the common room's surfaces and the session rooms.
    pub(super) open_rooms: Arc<tddy_daemon_livekit::connection_counters::OpenRooms>,
    /// The metrics store opened once for this runtime (`metrics_store:`): the same `Arc` is
    /// handed to the session host (for the orchestrator metrics tools) at mount time and to
    /// the runtime at `into_runtime`. Opened before the host is built, so it is opened only
    /// once — a second open would start a second sampler over the same day files.
    pub(super) metrics_store: Option<Arc<tddy_metrics_store::MetricsStore>>,
    /// Whether opening the metrics store was already attempted (at mount time), so
    /// `into_runtime` does not retry — and log — a failed open a second time.
    pub(super) metrics_store_attempted: bool,
    /// The session host once `install_session_host` has `Arc`'d it, shared with the metrics
    /// sampler's task-count closure: the store is opened before the host exists, but the
    /// closure only runs on sampler ticks, by which time this is filled.
    pub(super) session_host_slot: Arc<
        std::sync::OnceLock<Arc<tddy_session_lifecycle::connection_service::DaemonSessionHost>>,
    >,
    /// The daemon's app debug tools (`#app-debug` n1), built once at mount and shared by the
    /// exec-tool handler, the settings service and `AppDebugService`. `None` for a daemon built
    /// without authentication, which mounts no session services to build them from.
    pub(super) app_debug: Option<Arc<tddy_app_debug::AppDebug>>,
    pub(super) tasks: RuntimeTasks,
}

impl BuildContext {
    pub(super) fn new(
        config: DaemonConfig,
        options: RuntimeOptions,
        identity: Identity,
        index_supports: Arc<tddy_daemon_rpc::code_navigation::SupportRegistry>,
        coding_agents: Arc<tddy_agent_launch::spec_launch::HostCodingAgents>,
        git: GitProgram,
    ) -> Self {
        // One metrics registry per runtime (never global), built exactly when the config asks
        // for the private listener that serves it, or when the metrics store needs one to
        // record from. `tddy_build_info` carries this binary's version, so a scrape tells
        // which daemon it came from. Built first so the registries that count share it.
        let metrics = super::daemon_metrics_for(&config);
        // The one open-rooms counter this runtime counts every LiveKit room it holds in — the
        // common room's surfaces and the session rooms share it, so the gauge reads the daemon's
        // rooms, not one surface's.
        let open_rooms = tddy_daemon_livekit::connection_counters::OpenRooms::new(
            metrics.clone().map(|metrics| metrics as _),
        );
        let registries = Registries::open(
            &git,
            &config,
            &identity.user_resolver,
            &identity.keys.tddy_data_dir,
            metrics.clone(),
            Arc::clone(&open_rooms),
        );
        let plugins = Plugins::open(
            &config,
            &registries.shared_session_rooms,
            &identity.keys.room_tokens,
        );
        let telegram = Telegram::open(
            &config,
            &options,
            &identity.keys,
            &registries,
            &plugins,
            coding_agents.agents_shared(),
        );
        let relay = RelayIdle::open(&options);
        let tasks = RuntimeTasks {
            common_room: None,
            oauth_loopback_tunnel: None,
            local_socket: None,
            lsp_idle_reaper: None,
            index_daemon: None,
            tmux_tab_reattach: None,
            relay_idle_monitor: relay.relay_idle_monitor,
            telegram_identity_check: telegram.identity_check,
            telegram_inbound: telegram.inbound,
            credential_sync_publish_watch: None,
            metrics_sampler: None,
            freeze_watchdog: None,
        };
        // The toolcall relay this process serves and dials speaks this framing. A host that builds
        // the runtime more than once in one process keeps the first, which is the same one.
        let _ = tddy_core::toolcall::install_stdio_framing(tddy_stdio::framing());
        let _ = tddy_session_tool_client::install_stdio_framing(tddy_stdio::framing());
        let _ = tddy_daemon_sandbox::install_stdio_framing(tddy_stdio::framing());
        // Jails are spawned on this host's backend.
        let _ = tddy_daemon_sandbox_whole::install_platform_sandbox_backend();
        // The daemon calls the supervisor's privileged socket over this one.
        let _ = tddy_supervisor::install_stdio_framing(tddy_stdio::framing());
        // The spawn subsystem reaches that socket with this client.
        let _ = tddy_spawn::supervisors_slot::install_supervisors(std::sync::Arc::new(
            tddy_supervisor::SocketSupervisors,
        ));
        // And reached through the runner's host relay.
        let _ = tddy_daemon_sandbox::install_host_relay(std::sync::Arc::new(
            tddy_sandbox_runner::RunnerHostRelay,
        ));
        // A jailed session's tool calls run on the tool engine.
        let _ = tddy_daemon_sandbox::install_exec_tools(std::sync::Arc::new(
            tddy_tool_engine::EngineExecTools,
        ));
        let agent_tool_sockets = agent_tool_sockets_for_host(&options);
        if let Some(metrics) = &metrics {
            agent_tool_sockets.install_metrics(metrics.clone());
        }
        Self {
            git,
            config,
            options,
            identity,
            registries,
            plugins,
            coding_agents,
            telegram_hooks: telegram.hooks,
            lifecycle_telegram: telegram.lifecycle,
            idle_tracker: relay.idle_tracker,
            relay_shutdown: relay.relay_shutdown,
            peer_discovery: None,
            credential_sync_room: None,
            index_daemon_registry: None,
            index_supports,
            session_host: None,
            agent_tool_sockets,
            metrics,
            open_rooms,
            metrics_store: None,
            metrics_store_attempted: false,
            session_host_slot: Arc::new(std::sync::OnceLock::new()),
            app_debug: None,
            tasks,
        }
    }

    pub(super) fn mount_daemon_settings(&mut self) {
        let options = &self.options;
        let config = &self.config;
        let common_room = &self.registries.common_room;
        let config_service_authenticator = self.registries.config_service_authenticator.clone();
        let integration_board = Arc::clone(&self.plugins.integration_board);
        let app_debug = self.app_debug.clone();
        let rpc_entries = &mut self.identity.rpc_entries;
        // The daemon's own settings, read and written by its UI. Registered for every host — a desktop
        // application embedding the daemon is the one that most needs to configure it — and gated on the
        // same session token as every other daemon RPC.
        let config_service_impl = DaemonConfigServiceImpl::new(
            options.config_path.clone(),
            Arc::new(Mutex::new(config.clone())),
            Arc::clone(common_room) as Arc<dyn CommonRoomSupervisor>,
            config_service_authenticator,
        )
        .with_integration_status(integration_board);
        // The app debug tools, when this daemon built any — a daemon with no way to
        // authenticate built none, and its settings section is neither reported nor accepted.
        let config_service_impl = match app_debug {
            Some(tools) => config_service_impl.with_app_debug(tools),
            None => config_service_impl,
        };
        let config_service = DaemonConfigServiceServer::new(config_service_impl);
        rpc_entries.push(tddy_rpc::ServiceEntry {
            name: DaemonConfigServiceServer::<DaemonConfigServiceImpl>::NAME,
            service: Arc::new(config_service) as Arc<dyn tddy_rpc::RpcService>,
        });

        let service_name_strs: Vec<&str> = rpc_entries.iter().map(|e| e.name).collect();
        rpc_entries.push(tddy_service::reflection_entry_from_with_supplements(
            &service_name_strs,
            &[tddy_terminal_rpc::TERMINAL_SESSION_DESCRIPTOR_BYTES],
        ));
    }

    pub(super) fn serve_common_room(&mut self) {
        // Serve the daemon's RPC services on the LiveKit common room, so a client that can join the
        // room can invoke every service without an HTTP origin — and keep serving them on whatever
        // room the configuration names next. Joining is the host's to start: assembling a runtime
        // dials nothing.
        // The connector itself is the host's choice, made once in `RuntimeOptions` — LiveKit in
        // production, a hub in a suite.
        let parts = tddy_daemon_livekit::common_room_connector::CommonRoomParts {
            config: self.config.clone(),
            entries: cloned_entries(&self.identity.rpc_entries),
            peer_discovery: self.peer_discovery.take(),
            metrics: self.metrics.clone().map(|metrics| metrics as _),
            open_rooms: Arc::clone(&self.open_rooms),
        };
        self.tasks.common_room = Some(
            self.registries
                .common_room
                .task(self.options.common_room_connectors.connector(parts)),
        );

        // The roster every agent-tool socket serves, so a tool call over one reaches the very
        // handlers the UI does. A server daemon serves it on each session OS user's own socket; an
        // embedded daemon — which serves no HTTP listener and no tonic local socket, so this is the
        // only channel a *co-located agent* has to it — on one socket of this instance's own. Either
        // is bound when the first session that needs it starts.
        self.agent_tool_sockets
            .install_roster(cloned_entries(&self.identity.rpc_entries));
    }

    /// Open the resource-history store (`metrics_store:`) once, under the data dir, and hand
    /// its sampler to the runtime tasks. Called at mount time — before the session host is
    /// built, so the same `Arc` can be handed to it — and, for a daemon that never mounts
    /// (no authentication), from `into_runtime` as the fallback. A failed open logs and
    /// leaves the store `None` — the daemon still starts.
    pub(super) fn open_metrics_store(&mut self) {
        if self.metrics_store_attempted || !self.config.metrics_store.enabled {
            return;
        }
        self.metrics_store_attempted = true;
        let tasks = task_counts(self);
        let sessions = if self.config.metrics_store.session_processes {
            tddy_metrics_store::SessionProcessMetrics::On(session_roots(self))
        } else {
            tddy_metrics_store::SessionProcessMetrics::Off
        };
        match tddy_metrics_store::daemon_store(
            Arc::new(tddy_fs::DiskFs),
            &self.identity.keys.tddy_data_dir,
            tddy_metrics_store::StoreConfig {
                retention_days: self.config.metrics_store.retention_days,
            },
            tddy_metrics_store::SampledSources {
                limits: tddy_limits::LimitRegistry::process(),
                tasks,
                processes: Arc::new(tddy_metrics::OsProcesses),
                sessions,
            },
            std::time::SystemTime::now(),
        ) {
            Ok((store, sampler)) => {
                // The registry exists whenever the store is enabled (`daemon_metrics_for`
                // builds it for the store even with no `metrics:` listener), so the sampler
                // always has the daemon's own counters to record.
                let metrics = self
                    .metrics
                    .clone()
                    .expect("the metrics registry exists whenever the metrics store is enabled");
                let sampler = sampler.with_source(Arc::new(
                    tddy_metrics_store::DaemonMetricsSource::new(metrics),
                ));
                let interval =
                    std::time::Duration::from_secs(self.config.metrics_store.sample_interval_secs);
                self.tasks.metrics_sampler = Some((sampler, interval));
                self.metrics_store = Some(store);
            }
            Err(error) => {
                log::error!(target: "tddy_daemon", "metrics store failed to open: {error}");
            }
        }
    }

    pub(super) fn into_runtime(mut self) -> DaemonRuntime {
        // Normally already opened at mount time (so the session host shares the `Arc`); this
        // second attempt is a no-op then, and a safety net for a mount path that skipped it.
        self.open_metrics_store();
        let metrics_store = self.metrics_store.take();
        DaemonRuntime {
            entries: self.identity.rpc_entries,
            metrics: self.metrics,
            metrics_store,
            config: self.config,
            cli_sessions: self.registries.shared_cli_manager,
            session_host: self.session_host,
            lifecycle_telegram: self.lifecycle_telegram,
            relay_shutdown: self.relay_shutdown,
            index_daemon: self.index_daemon_registry,
            tasks: self.tasks,
            credential_vaults: self.identity.credential_vaults,
        }
    }
}

/// The sampler's task counts: the session host's registry, counted by state. The registry's
/// `list` is async and the sampler's closure is not, so the count runs on the runtime's
/// blocking pool; with no host (or no runtime) there is nothing to count.
fn task_counts(context: &BuildContext) -> tddy_metrics_store::TaskCounts {
    // The store is opened before the session host exists, so the closure reads the host
    // through the slot `install_session_host` fills; before that there is nothing to count.
    let slot = Arc::clone(&context.session_host_slot);
    Arc::new(move || {
        let Some(host) = slot.get().cloned() else {
            return Vec::new();
        };
        let registry = host.task_registry();
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return Vec::new();
        };
        let handles = tokio::task::block_in_place(|| handle.block_on(registry.list()));
        let mut counts: Vec<(String, u64)> = Vec::new();
        for task in handles {
            let state = match task.status() {
                tddy_task::TaskStatus::Pending => "pending",
                tddy_task::TaskStatus::Running => "running",
                tddy_task::TaskStatus::Completed { .. } => "completed",
                tddy_task::TaskStatus::Failed { .. } => "failed",
                tddy_task::TaskStatus::Cancelled => "cancelled",
            };
            match counts.iter_mut().find(|(name, _)| name == state) {
                Some((_, count)) => *count += 1,
                None => counts.push((state.to_string(), 1)),
            }
        }
        counts.sort();
        counts
    })
}

/// The sampler's per-session process roots: every live local session's agent and shell
/// terminals, answered by the session host on each tick. The host's answer is async and the
/// sampler's closure is not, so it runs on the runtime's blocking pool; with no host (or no
/// runtime) there is nothing to walk.
fn session_roots(context: &BuildContext) -> tddy_metrics_store::SessionRootsProvider {
    // The store is opened before the session host exists, so the closure reads the host
    // through the slot `install_session_host` fills; before that there is nothing to walk.
    let slot = Arc::clone(&context.session_host_slot);
    Arc::new(move || {
        let Some(host) = slot.get().cloned() else {
            return Vec::new();
        };
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return Vec::new();
        };
        tokio::task::block_in_place(|| {
            handle.block_on(
                host.terminal_sessions()
                    .session_process_roots(host.tddy_data_dir()),
            )
        })
    })
}

fn agent_tool_sockets_for_host(
    options: &RuntimeOptions,
) -> Arc<tddy_daemon_kernel::agent_tool_sockets::AgentToolSockets> {
    Arc::new(
        tddy_daemon_kernel::agent_tool_sockets::AgentToolSockets::new(
            match options.host {
                RuntimeHost::Embedded => {
                    tddy_daemon_kernel::agent_tool_sockets::AgentToolSocketPlacement::Embedded
                }
                RuntimeHost::Binary
                    if std::env::var_os(tddy_daemon_kernel::users_file::USERS_FILE_ENV)
                        .is_some() =>
                {
                    tddy_daemon_kernel::agent_tool_sockets::AgentToolSocketPlacement::Supervised
                }
                RuntimeHost::Binary => {
                    tddy_daemon_kernel::agent_tool_sockets::AgentToolSocketPlacement::PerOsUser
                }
            },
            tddy_stdio::framing(),
            std::sync::Arc::new(tddy_fs::DiskFs),
        ),
    )
}
