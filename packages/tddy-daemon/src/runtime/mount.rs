//! The session-bound half of `build`: everything that needs a way to resolve a session token to a
//! login — the resolvers, the host, the families served above it and the local socket.
//!
//! TODO(restructure-engine): `runtime::build` was decomposed by hand around `BuildContext` (D1);
//! every body below is a verbatim slice of the old function, bound to its old local names by the
//! prologue of the method that holds it.

use super::build_context::BuildContext;
use super::*;
use tddy_daemon_auth::SessionTokens;
use tddy_daemon_kernel::{SessionUserResolver, SessionsBaseResolver};
use tddy_daemon_livekit::common_room_supervisor::PeerDiscoveryHandles;
use tddy_daemon_livekit::livekit_peer_discovery::{AdvertisedSigningKey, LiveKitDiscoveryHandles};
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_session_lifecycle::remote_git_service::ProjectsDirResolver;

/// What every service mounted below is built from.
pub(super) struct Mount {
    pub(super) config_arc: Arc<DaemonConfig>,
    pub(super) session_tokens: SessionTokens,
    pub(super) livekit_discovery: Option<LiveKitDiscoveryHandles>,
    pub(super) user_resolver: SessionUserResolver,
    pub(super) sessions_base_resolver: SessionsBaseResolver,
    pub(super) projects_dir_resolver: ProjectsDirResolver,
    pub(super) bsp_session_resolver: tddy_bsp::bsp_service::SessionPathsResolver,
    pub(super) chat_workspace_roots: tddy_model_registry::ChatWorkspaceRoots,
}

/// The services shared by the host and the entries mounted beside it.
pub(super) struct Shared {
    pub(super) model_registry: Arc<tddy_model_registry::ModelRegistryStore>,
    pub(super) session_notification_bus:
        Arc<tddy_session_lifecycle::session_notifications::SessionNotificationBus>,
    /// The project notification log the bus records into, which the project-home inbox tools read
    /// (`#home-inbox` 7/8).
    pub(super) project_notification_log:
        Arc<tddy_session_activity::project_notification_log::ProjectNotificationLog>,
    /// The orchestrators' session watches over that log (`#activity-wake` 2/3).
    pub(super) session_watches: Arc<tddy_session_activity::session_watches::SessionWatchStore>,
    /// The session liveness every watcher on a timer prunes by — the one answer to "which
    /// sessions are live", shared by the trunk watch and the codebase-connection watcher.
    pub(super) session_liveness: Arc<tddy_session_lifecycle::connection_service::HostLiveness>,
    /// The watcher of every split session's codebase host, fed by peer discovery and the peer
    /// calls' outcomes, publishing on the bus above.
    pub(super) codebase_connections:
        Arc<tddy_session_activity::codebase_connection::CodebaseConnectionWatcher>,
    /// What the bus's wake trigger sends, taken by the waker once the handlers exist
    /// (`#activity-wake` 3/3).
    pub(super) wake_cues:
        std::sync::Mutex<Option<tddy_daemon_rpc::exec_tool::watch_wake::WakeCues>>,
    /// What the bus's automations trigger sends, taken by the runner once the handlers exist
    /// (`#automations` 2/4).
    pub(super) automation_cues:
        std::sync::Mutex<Option<tddy_daemon_rpc::exec_tool::automation_runner::AutomationCues>>,
    pub(super) host_prompts: Arc<dyn tddy_session_lifecycle::host_prompts::HostPromptRegistry>,
}

/// The two services a host serves and the local socket re-serves.
pub(super) struct Served {
    pub(super) host_service_impl: Arc<tddy_host_service::HostServiceImpl>,
    pub(super) worktree_service_impl: Arc<tddy_worktree_service::WorktreeServiceImpl>,
    /// The session host roster behind the host service, for the task tools' `RosterHostIds`.
    pub(super) host_roster: Arc<tddy_host_roster::HostRoster>,
    /// The lifecycles the roster was wired with, which the host tools resolve a host's
    /// start, stop and scheduled shutdown through (`#host-roster` 9/10).
    pub(super) host_lifecycles: Arc<dyn tddy_host_service::host_lifecycle::HostLifecycleResolver>,
    pub(super) vm_manager: Arc<tddy_vm::VmManager>,
}

/// The one VM manager for the whole daemon: the VM service and the host wiring share it, so a
/// VM started over RPC is the VM the roster lists and the lifecycle resolves.
pub(super) fn build_vm_manager(tddy_data_dir: &std::path::Path) -> Arc<tddy_vm::VmManager> {
    let vm_library = {
        let user = std::env::var("USER").unwrap_or_else(|_| "root".to_string());
        let base = tddy_session_lifecycle::user_sessions_path::tddy_data_root_matching_child(
            &user,
            Some(tddy_data_dir),
        )
        .unwrap_or_else(|| std::path::PathBuf::from("/tmp"));
        let library = tddy_vm::VmLibrary::new(base);
        if let Err(e) = library.init() {
            log::error!(
                "Failed to initialize VM & Image Library at {}: {e}",
                library.root().display()
            );
        }
        library
    };
    Arc::new(tddy_vm::VmManager::from_library(
        vm_library,
        Box::new(tddy_vm::QemuVm),
    ))
}

/// What mounting the session host produced.
pub(super) struct Hosted {
    pub(super) connection_arc: Arc<DaemonSessionHost>,
    pub(super) rpc_handlers: tddy_daemon_rpc::RpcHandlers,
    pub(super) task_registry: tddy_task::TaskRegistry,
    pub(super) session_admissions:
        Arc<tddy_daemon_livekit::session_admission_service::SessionAdmissionRegistry>,
}

/// Everything the entries below are mounted from.
pub(super) struct Mounted {
    pub(super) mount: Mount,
    pub(super) shared: Shared,
    pub(super) served: Served,
    pub(super) hosted: Hosted,
    pub(super) livekit_service: Arc<tddy_daemon_livekit::livekit_service::LiveKitServiceImpl>,
}

impl BuildContext {
    /// Mount the services that need a session identity; a daemon with no way to authenticate
    /// mounts none of them.
    pub(super) async fn mount_session_services(&mut self) -> anyhow::Result<()> {
        let identity = &mut self.identity;
        let (Some(user_resolver), Some(session_tokens), Some(advertised_signing_key)) = (
            identity.user_resolver.take(),
            identity.session_tokens.take(),
            identity.advertised_signing_key.take(),
        ) else {
            return Ok(());
        };
        let config_arc = Arc::new(self.config.clone());
        self.record_own_host();
        let livekit_discovery = self.join_peer_discovery(&config_arc, advertised_signing_key);
        let mut mount = self.open_mount(config_arc, user_resolver, session_tokens);
        mount.livekit_discovery = livekit_discovery;
        let shared = self.open_shared(&mount.sessions_base_resolver).await?;
        self.forward_agent_ends(&mount, &shared);
        let served = self.open_served(&mount, &shared);
        // A VM's run record outlives the daemon: reconcile before anything serves, so a VM
        // whose qemu is still alive reads running and a dead one reads stopped.
        if let Err(error) = served
            .vm_manager
            .reconcile_run_records(&tddy_vm::OsProcessProbe)
            .await
        {
            log::error!("reconcile VM run records: {error}");
        }
        self.manage_index_daemon(&mount.config_arc);
        let askpass_endpoint = self.bind_askpass(&shared, &served).await?;
        // Open the metrics store before the host is built so the host and the runtime share
        // the one `Arc` (and its one sampler); `into_runtime` reuses this store.
        self.open_metrics_store();
        let connection_impl =
            self.build_session_host(&mut mount, &shared, &served, askpass_endpoint)?;
        let connection_impl = match self.metrics_store.clone() {
            Some(store) => connection_impl.with_metrics_store(store),
            None => connection_impl,
        };
        let connection_impl = connection_impl
            .with_session_watches(Arc::clone(&shared.session_watches))
            .with_trunk_watch(
                Arc::clone(&shared.session_notification_bus),
                Arc::clone(&shared.session_liveness),
            )
            .with_codebase_watch(
                Arc::clone(&shared.codebase_connections),
                Arc::clone(&shared.session_liveness),
            )
            .with_metrics(self.metrics.clone())
            .with_automations_opened(
                &self.identity.keys.tddy_data_dir,
                tddy_daemon_kernel::now_unix_ms(),
            )?;
        // Peer discovery's handles are completed with the codebase-connection watcher now that it
        // exists: the discovery loop feeds it snapshots, the peer forwarder its call outcomes.
        if let Some(handles) = self.peer_discovery.as_mut() {
            handles.codebase_watcher = Some(Arc::clone(&shared.codebase_connections));
        }
        let hosted = self.install_session_host(connection_impl);
        // The kept tasks of the last run outlive the restart: restore them (and their logs) from
        // the store before anything serves — a restored task is failed when it never finished.
        hosted.task_registry.restore_kept().await.map_err(|error| {
            anyhow::anyhow!("restoring kept tasks from the task store: {error}")
        })?;
        // The host owns the GitHub inbox the session inspector's PR tab reads through; the worktree
        // service is built before it, so the source is attached now.
        served
            .worktree_service_impl
            .attach_pull_requests(Arc::clone(&hosted.connection_arc)
                as Arc<dyn tddy_worktree_service::pull_request_view::SessionPullRequests>);
        // The project-home tools answer host questions from the daemon's wired host
        // service — the one `HostService` is served from, with its Coder vaults — so an
        // orchestrator's start lists and resolves the derived hosts this daemon reaches
        // for the caller (`#remote-shell` 11/11).
        hosted
            .rpc_handlers
            .attach_host_service(Arc::clone(&served.host_service_impl));
        // The orchestrator task tools over the shared registry, scoped to what the caller may
        // follow (`#host-roster` 5/10): its own tasks, its children's, and the start/stop tasks
        // of hosts on its roster. The sessions base is the daemon's data dir — the
        // sessions-base resolver answers it for every user — and the roster ids come from the
        // daemon's own `HostRoster`, behind the same host service above. Attached without peers:
        // a call naming another daemon answers that daemon is unreachable rather than silently
        // serving locally (see `DaemonTaskTools::run`).
        {
            use tddy_daemon_rpc::exec_tool::task_tools::{DaemonTaskTools, SessionTaskScope};
            let roster_ids = Arc::new(crate::host_roster_wiring::RosterHostIdsOverRoster::new(
                Arc::clone(&served.host_roster),
                mount.sessions_base_resolver.clone(),
                &mount.config_arc,
            ));
            let scope = Arc::new(SessionTaskScope::new(
                self.identity.keys.tddy_data_dir.clone(),
                roster_ids,
            ));
            let tools = DaemonTaskTools::new(
                hosted.task_registry.clone(),
                scope,
                tddy_daemon_kernel::daemon_identity::local_instance_id_for_config(
                    &mount.config_arc,
                ),
            );
            hosted.rpc_handlers.attach_task_tools(Arc::new(tools));
        }
        // The orchestrator host tools over the daemon's roster and the lifecycles it was
        // wired with (`#host-roster` 9/10): listing, adding and removing roster hosts,
        // starting and stopping them, and rescheduling a scheduled shutdown — every
        // operation on a host the caller's own roster holds.
        {
            use tddy_daemon_rpc::exec_tool::host_tools::HostToolSources;
            let sources = Arc::new(HostToolSources::new(
                Arc::clone(&served.host_roster),
                Arc::clone(&served.host_lifecycles),
                hosted.task_registry.clone(),
            ));
            hosted.rpc_handlers.attach_host_tools(sources);
        }
        // The daemon's app debug tools (`#app-debug` n1): one instance shared by the exec-tool
        // handler, the settings service and the `AppDebugService` entry mounted below.
        self.build_app_debug(&mount, &hosted);
        start_watch_waker(&shared, &hosted);
        start_automation_runner(&shared, &hosted);
        // The relay runs for the daemon's life, beside the log it reads (n5); its handle is not kept.
        drop(hosted.rpc_handlers.start_notification_relay(
            self.identity.keys.tddy_data_dir.clone(),
            tddy_daemon_rpc::exec_tool::notification_relay::RelayTimings::default(),
        ));
        // The trunk watch runs for the daemon's life; its handle is not kept.
        drop(hosted.connection_arc.spawn_trunk_watch());
        // The codebase-connection settle tick runs for the daemon's life; its handle is not kept.
        drop(hosted.connection_arc.spawn_codebase_settle());
        // Armed schedules outlive a restart: their queues are watched again (`#workqueue` 14/14).
        drop(hosted.rpc_handlers.start_armed_schedule_watchers());
        // A registered group stack outlives a restart: its queue is followed again (`#pr-groups` 4/5).
        drop(hosted.rpc_handlers.start_stack_followers());
        self.register_code_intelligence(&hosted.task_registry);
        let livekit_service = livekit_service(&mount);
        let mounted = Mounted {
            mount,
            shared,
            served,
            hosted,
            livekit_service,
        };
        self.mount_local_socket(&mounted);
        self.mount_session_entries(&mounted);
        self.mount_family_entries(&mounted);
        self.mount_app_debug_entry();
        self.mount_host_entries(&mounted);
        self.mount_model_entries(&mounted);
        self.mount_remote_entries(&mounted);
        self.mount_action_entries(&mounted);
        self.mount_vm_entry(&mounted);
        self.mount_screen_sharing_entry(&mounted);
        self.mount_accounts_entry(&mounted);
        Ok(())
    }

    pub(super) fn record_own_host(&self) {
        let host_registry = &self.identity.keys.host_registry;
        let config = &self.config;
        // The local row is the daemon's own, and nothing else records it: the peer registry
        // deliberately holds only *remote* participants, and a daemon with LiveKit switched off
        // never syncs a room at all. Recorded at startup so `first_seen` for this machine means
        // "since tddy first ran here" rather than "since a browser first asked".
        if let Err(e) = host_registry.record_sighting(
            &tddy_session_lifecycle::host_registry::local_host_sighting(config),
            tddy_session_lifecycle::host_registry::now_unix_ms(),
        ) {
            log::warn!("host registry: could not record this daemon's own entry: {e}");
        }
    }

    pub(super) fn join_peer_discovery(
        &mut self,
        config_arc: &Arc<DaemonConfig>,
        advertised_signing_key: AdvertisedSigningKey,
    ) -> Option<LiveKitDiscoveryHandles> {
        // Peer discovery over the common room. The registry and the room slot are the handles the
        // roster is built from; the task that fills them is the host's to start.
        match self.identity.keys.common_room_peers.take() {
            Some((target, registry)) => {
                let room_slot = Arc::new(tokio::sync::RwLock::new(None));
                log::info!(
                    "LiveKit common-room peer discovery configured (room {:?})",
                    target.room()
                );
                self.peer_discovery = Some(PeerDiscoveryHandles {
                    registry: registry.clone(),
                    room_slot: room_slot.clone(),
                    // Announced on every connection to the common room, so a peer holding one of
                    // this daemon's tokens can find the key that verifies it.
                    signing_key: advertised_signing_key,
                    status: self.plugins.livekit_status.clone(),
                    // Completed once the session host is built and its codebase watcher exists;
                    // before that, peer discovery runs with nothing to feed.
                    codebase_watcher: None,
                    metrics: self.metrics.clone(),
                    open_rooms: Arc::clone(&self.open_rooms),
                });
                self.tasks.oauth_loopback_tunnel = Some(OauthLoopbackTunnel {
                    config: config_arc.clone(),
                    room_slot: room_slot.clone(),
                });
                self.credential_sync_room = Some((registry.clone(), room_slot.clone()));
                Some(tddy_daemon_livekit::livekit_peer_discovery::LiveKitDiscoveryHandles {
                    eligible_daemon_source: Arc::new(
                        tddy_daemon_livekit::livekit_peer_discovery::LiveKitEligibleDaemonSource::new(
                            config_arc.clone(),
                            registry,
                            room_slot.clone(),
                        ),
                    )
                        as Arc<dyn tddy_session_lifecycle::multi_host::EligibleDaemonSource>,
                    common_room_livekit_room: room_slot,
                })
            }
            None => None,
        }
    }

    pub(super) fn open_mount(
        &self,
        config_arc: Arc<DaemonConfig>,
        user_resolver: SessionUserResolver,
        session_tokens: SessionTokens,
    ) -> Mount {
        let config = &self.config;
        let tddy_data_dir = &self.identity.keys.tddy_data_dir;
        let sessions_base_resolver: tddy_daemon_kernel::SessionsBaseResolver = {
            let dd = tddy_data_dir.clone();
            Arc::new(move |user: &str| {
                tddy_session_lifecycle::user_sessions_path::sessions_base_for_user(user, Some(&dd))
            })
        };
        // Every project a daemon serves is resolved against *that OS user's own* registry, so
        // this mirrors `sessions_base_resolver` one directory down.
        let projects_dir_resolver: tddy_session_lifecycle::remote_git_service::ProjectsDirResolver = {
            let dd = tddy_data_dir.clone();
            Arc::new(move |user: &str| {
                tddy_session_lifecycle::user_sessions_path::projects_path_for_user(user, Some(&dd))
            })
        };
        let bsp_session_resolver =
            bsp_session_resolver(&user_resolver, config, &sessions_base_resolver);
        let chat_workspace_roots = chat_workspace_roots(
            &user_resolver,
            config,
            &sessions_base_resolver,
            &projects_dir_resolver,
        );
        Mount {
            config_arc,
            session_tokens,
            livekit_discovery: None,
            user_resolver,
            sessions_base_resolver,
            projects_dir_resolver,
            bsp_session_resolver,
            chat_workspace_roots,
        }
    }
}

fn livekit_service(mount: &Mount) -> Arc<tddy_daemon_livekit::livekit_service::LiveKitServiceImpl> {
    tddy_daemon_livekit::build_livekit_service(
        tddy_daemon_livekit::livekit_rooms_stream::room_roster_from_config(
            mount.config_arc.livekit.as_ref(),
        ),
        mount.user_resolver.clone(),
    )
}

fn bsp_session_resolver(
    user_resolver: &SessionUserResolver,
    config: &DaemonConfig,
    sessions_base_resolver: &SessionsBaseResolver,
) -> tddy_bsp::bsp_service::SessionPathsResolver {
    let user_resolver = user_resolver.clone();
    let config = config.clone();
    let sessions_base_resolver = sessions_base_resolver.clone();
    Arc::new(move |token: &str, session_id: &str| {
        let github_user = (user_resolver)(token)
            .ok_or_else(|| tddy_rpc::Status::unauthenticated("invalid or expired session"))?;
        let os_user = config
            .os_user_for_github(&github_user)
            .ok_or_else(|| tddy_rpc::Status::permission_denied("user not mapped to OS user"))?
            .to_string();
        tddy_core::session_lifecycle::validate_session_id_segment(session_id)
            .map_err(|e| tddy_rpc::Status::invalid_argument(e.message()))?;
        let sessions_base = (sessions_base_resolver)(&os_user)
            .ok_or_else(|| tddy_rpc::Status::internal("could not resolve sessions path"))?;
        let repo_root =
            tddy_session_lifecycle::workspace_session::resolve_worktree_root_for_session(
                &sessions_base,
                session_id,
            )?;
        let session_dir =
            tddy_core::session_lifecycle::unified_session_dir_path(&sessions_base, session_id);
        Ok((session_dir, repo_root))
    })
}

fn chat_workspace_roots(
    user_resolver: &SessionUserResolver,
    config: &DaemonConfig,
    sessions_base_resolver: &SessionsBaseResolver,
    projects_dir_resolver: &ProjectsDirResolver,
) -> tddy_model_registry::ChatWorkspaceRoots {
    let user_resolver = user_resolver.clone();
    let config = config.clone();
    let sessions_base_resolver = sessions_base_resolver.clone();
    let projects_dir_resolver = projects_dir_resolver.clone();
    Arc::new(move |token: &str| {
        operator_workspace_roots(
            &config,
            &user_resolver,
            &sessions_base_resolver,
            &projects_dir_resolver,
            token,
        )
    })
}

/// Where a model chat may run an assistant's tools, for the operator holding `token`.
fn operator_workspace_roots(
    config: &DaemonConfig,
    user_resolver: &SessionUserResolver,
    sessions_base_resolver: &SessionsBaseResolver,
    projects_dir_resolver: &ProjectsDirResolver,
    token: &str,
) -> Result<Vec<PathBuf>, tddy_model_registry::ModelRegistryError> {
    use tddy_model_registry::ModelRegistryError;
    let github_user = (user_resolver)(token).ok_or_else(|| {
        ModelRegistryError::PermissionDenied("invalid or expired session token".to_string())
    })?;
    let os_user = config
        .os_user_for_github(&github_user)
        .ok_or_else(|| {
            ModelRegistryError::PermissionDenied("user not mapped to OS user".to_string())
        })?
        .to_string();
    let sessions_base = (sessions_base_resolver)(&os_user).ok_or_else(|| {
        ModelRegistryError::InvalidWorkspace(
            "could not resolve this operator's sessions path".to_string(),
        )
    })?;
    let projects_dir = (projects_dir_resolver)(&os_user).ok_or_else(|| {
        ModelRegistryError::InvalidWorkspace(
            "could not resolve this operator's projects path".to_string(),
        )
    })?;
    // Every session worktree this operator has, plus every project checkout their
    // own registry names — including per-host checkouts of the same project.
    let mut roots = vec![sessions_base.join("sessions")];
    let projects =
        tddy_session_lifecycle::project_storage::read_projects(&projects_dir).map_err(|e| {
            ModelRegistryError::InvalidWorkspace(format!(
                "could not read this operator's projects: {e}"
            ))
        })?;
    for project in projects {
        roots.push(std::path::PathBuf::from(&project.main_repo_path));
        roots.extend(
            project
                .host_repo_paths
                .values()
                .map(std::path::PathBuf::from),
        );
    }
    Ok(roots)
}

/// Wake this host's idle watching orchestrators (`#activity-wake` 3/3), from the cues of the trigger
/// `open_shared` registered on the bus.
fn start_watch_waker(shared: &Shared, hosted: &Hosted) {
    let cues = shared
        .wake_cues
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    if let Some(cues) = cues {
        hosted.rpc_handlers.start_watch_waker(
            cues,
            tddy_daemon_rpc::exec_tool::watch_wake::WakeTimings::default(),
        );
    }
}

/// Run this host's automations engine (`#automations` 2/4), over the cues the bus's automations
/// trigger registered at `open_shared`. Nothing to start on a host with no automations store: the
/// cues are dropped, and the trigger's sends then fall quietly away.
fn start_automation_runner(shared: &Shared, hosted: &Hosted) {
    if hosted.rpc_handlers.automation_engine().is_none() {
        return;
    }
    let cues = shared
        .automation_cues
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    if let Some(cues) = cues {
        drop(hosted.rpc_handlers.start_automation_runner(cues));
    }
}
