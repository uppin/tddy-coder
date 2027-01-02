//! The session-bound half of `build`: everything that needs a way to resolve a session token to a
//! login — the resolvers, the host, the families served above it and the local socket.
//!
//! TODO(restructure-engine): `runtime::build` was decomposed by hand around `BuildContext` (D1);
//! every body below is a verbatim slice of the old function, bound to its old local names by the
//! prologue of the method that holds it.

mod workspace_roots;

use super::build_context::BuildContext;
use super::*;
use crate::runtime::mount::workspace_roots::bsp_session_resolver;
use crate::runtime::mount::workspace_roots::chat_workspace_roots;
use crate::runtime::mount::workspace_roots::start_automation_runner;
use crate::runtime::mount::workspace_roots::start_watch_waker;
use tddy_daemon_auth_session_tokens::SessionTokens;
use tddy_daemon_kernel::{SessionUserResolver, SessionsBaseResolver};
use tddy_daemon_livekit::common_room_supervisor::PeerDiscoveryHandles;
use tddy_daemon_livekit::livekit_peer_discovery::{AdvertisedSigningKey, LiveKitDiscoveryHandles};
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_worktree_service::api::remote_git::ProjectsDirResolver;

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
    /// The hook-log followers the bus's target-inbox subscriber delivers through, owned
    /// by the session host once it is built (`#host-launch` 4/5).
    pub(super) target_hook_followers: tddy_agent_launch::remote_hook_follower::RemoteHookFollowers,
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
    pub(super) host_prompts: Arc<dyn tddy_host_service::host_prompts::HostPromptRegistry>,
    /// The queue's item state on this daemon: what records a session's lifecycle on its work item
    /// wherever the queue is held, and what takes another daemon's item state (`#queue-truth`
    /// 4/12). Its routes are attached once the RPC handlers exist.
    pub(super) queue_sync: Arc<super::queue_sync::QueueSyncHost>,
}

/// The two services a host serves and the local socket re-serves.
pub(super) struct Served {
    pub(super) host_service_impl: Arc<tddy_host_service::HostServiceImpl>,
    pub(super) worktree_service_impl: Arc<tddy_worktree_service::WorktreeServiceImpl>,
    /// The prompt asker a key's passphrase is answered through (`#key-unlock` 1/7), shared by the
    /// session host and the daemon-run git's key gate.
    pub(super) askpass_endpoint: Arc<tddy_host_service::askpass::AskpassEndpoint>,
    /// The gate that settles the daemon-run git's SSH key before it runs (`#key-unlock` 5/7),
    /// shared by the worktree service, the session host and the queue fetch.
    pub(super) git_key_gate: Arc<dyn tddy_worktree_service::api::git_key_gate::GitKeyGate>,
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
        let base =
            tddy_daemon_kernel::user_paths::sessions_base_for_user(&user, Some(tddy_data_dir))
                .unwrap_or_else(|| std::path::PathBuf::from("/tmp"));
        let library = tddy_vm::VmLibrary::with_fs(base, std::sync::Arc::new(tddy_fs::DiskFs));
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
    /// The demo VM service the host was given, served by the local socket too.
    pub(super) demo_vm: Arc<tddy_demo_vm_service::demo_vm_service::DemoVmServiceImpl>,
    /// The daemon's one shared task registry, held concretely: `restore_kept` and the wired
    /// task tools are the registry's own, not the `Tasks` port's.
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
    /// Mount the services that need a session identity. Every daemon holds one — the signing key
    /// is loaded with or without a `github:` block — so every daemon mounts them.
    pub(super) async fn mount_session_services(&mut self) -> anyhow::Result<()> {
        let user_resolver = self.identity.user_resolver.clone();
        let session_tokens = self.identity.session_tokens.clone();
        let advertised_signing_key = self.identity.advertised_signing_key.clone();
        let config_arc = Arc::new(self.config.clone());
        self.record_own_host();
        let livekit_discovery = self.join_peer_discovery(&config_arc, advertised_signing_key);
        let mut mount = self.open_mount(config_arc, user_resolver, session_tokens);
        mount.livekit_discovery = livekit_discovery;
        let shared = self.open_shared(&mount.sessions_base_resolver).await?;
        self.forward_agent_ends(&mount, &shared);
        self.record_agent_runs(&mount);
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
        let askpass_endpoint = served.askpass_endpoint.clone();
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
            .with_session_watches(Arc::new(
                tddy_session_activity::session_watches::logged::LoggedSessionWatches {
                    store: Arc::clone(&shared.session_watches),
                    log: Arc::clone(&shared.project_notification_log),
                },
            ))
            .with_trunk_watch(
                Arc::clone(&shared.session_notification_bus),
                Arc::clone(&shared.session_liveness),
                Arc::new(tddy_git::GitCli),
                super::github_ports::trunk_github(),
            )
            .with_codebase_watch(
                Arc::clone(&shared.codebase_connections),
                Arc::clone(&shared.session_liveness),
            )
            .with_metrics(self.metrics.clone().map(|metrics| metrics as _))
            // A stop, a shutdown and the freeze watchdog capture an agent with the OS's own tools.
            .with_agent_capturer(Arc::new(tddy_process_capture::OsCapturer {
                processes: Arc::new(tddy_metrics::OsProcesses),
            }))
            // A restored shell or jailed tab runs the session user's login shell.
            .with_login_shells(Arc::new(tddy_terminal_rpc::login_shell::OsLoginShells))
            // A session room serves the session's terminals through this.
            .with_terminal_serving(Arc::new(tddy_terminal_rpc::ServedTerminals))
            // A store that cannot be opened stops the daemon: a host that cannot keep its
            // automations does not start half-keeping them.
            .with_automations(Arc::new(tddy_automations::AutomationStore::open(
                &self.identity.keys.tddy_data_dir,
                tddy_daemon_kernel::now_unix_ms(),
            )?))
            // A start that asks for a semantic index builds it with the local model.
            .with_semantic_indexer(Arc::new(tddy_semantic_index::LocalSemanticIndexer));
        // Peer discovery's handles are completed with the codebase-connection watcher now that it
        // exists: the discovery loop feeds it snapshots, the peer forwarder its call outcomes.
        if let Some(handles) = self.peer_discovery.as_mut() {
            handles.codebase_watcher = Some(Arc::clone(&shared.codebase_connections) as _);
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
                as Arc<
                    dyn tddy_worktree_service::api::session_pull_requests::SessionPullRequests,
                >);
        // The project-home tools answer host questions from the daemon's wired host
        // service — the one `HostService` is served from, with its Coder vaults — so an
        // orchestrator's start lists and resolves the derived hosts this daemon reaches
        // for the caller (`#remote-shell` 11/11).
        hosted
            .rpc_handlers
            .attach_host_service(Arc::clone(&served.host_service_impl) as _);
        // The `gh` a session's account access asks is the one on the spawned child's `PATH`, run as
        // this daemon forks it — never brokered, so not the host's own `gh`.
        hosted.rpc_handlers.attach_forked_gh(Arc::new(
            tddy_host_service::GithubCli::on_spawn_child_path(
                Arc::new(tddy_fs::DiskFs),
                Arc::new(tddy_spawn::brokered_user_runner::BackendUserRunner::new(
                    tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
                    Arc::new(tddy_fs::DiskFs),
                )),
            ),
        ));
        // Their stack operations run in the work queue engine of this process.
        hosted
            .rpc_handlers
            .attach_work_queue_engine(Arc::new(tddy_work_queue::port::LocalWorkQueueEngine));
        // The stack tools and the work-queue family reach GitHub's REST API. Attached before the
        // followers and watchers below start, which read it.
        hosted.rpc_handlers.attach_stack_github(Arc::new(
            super::github_ports::RealWorkQueueGithubClients::on(Arc::new(tddy_fs::DiskFs)),
        ));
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
                std::sync::Arc::new(tddy_fs::DiskFs),
                self.identity.keys.tddy_data_dir.clone(),
                roster_ids,
            ));
            let tools = DaemonTaskTools::new(
                Arc::new(hosted.task_registry.clone()),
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
                served.host_roster.clone(),
                Arc::clone(&served.host_lifecycles),
                Arc::new(hosted.task_registry.clone()),
            ));
            hosted.rpc_handlers.attach_host_tools(sources);
        }
        // The daemon's app debug tools (`#app-debug` n1): one instance shared by the exec-tool
        // handler, the settings service and the `AppDebugService` entry mounted below.
        self.build_app_debug(&mount, &hosted);
        start_watch_waker(&shared, &hosted);
        start_automation_runner(&shared, &hosted);
        // Item state for a queue on another daemon is called to its host and taken from its peers
        // through the handlers built above (`#queue-truth` 4/12).
        shared
            .queue_sync
            .attach_routes(hosted.rpc_handlers.queue_host_routes());
        hosted
            .rpc_handlers
            .attach_remote_signals(Arc::clone(&shared.queue_sync) as _);
        // What holds a ready item back reads each host's disk and shutdown from the roster, and is
        // evaluated again on each roster update (`#queue-truth` 6/12).
        shared.queue_sync.attach_roster(
            Arc::clone(&served.host_roster),
            Arc::clone(&mount.config_arc),
        );
        // A queue's trunk is read from the host's GitHub inbox when a commit lands on it or the
        // checks at its tip settle, and once at the daemon's start (`#queue-truth` 12/12).
        let inbox_host = Arc::clone(&hosted.connection_arc);
        shared.queue_sync.attach_trunk_readings(
            Arc::clone(&mount.config_arc),
            Arc::new(move |os_user, github_subject, queues| {
                inbox_host.queue_trunk_readings(os_user, github_subject, queues)
            }),
        );
        // Read once now, so a merge armed before the restart waits on a trunk somebody has read.
        shared.queue_sync.sweep_trunks();
        // The worktree each item's session works in is read once now, from the queues stored here
        // (`#queue-truth` 10/12); after this it is read on the events that change it.
        shared.queue_sync.sweep_worktrees(&mount.config_arc);
        // An edit of a queue's limits evaluates its holds again, from the tool and from the RPC.
        hosted
            .rpc_handlers
            .attach_holds_refresh(Arc::clone(&shared.queue_sync) as _);
        // A question the queue's owner puts to the operator, and the operator's answer, are kept
        // through the queues this daemon holds (`#queue-truth` 9/12).
        hosted.rpc_handlers.attach_operator_decisions(Arc::new(
            tddy_work_queue::state_sync::HostOperatorDecisions::new(
                Arc::clone(&shared.queue_sync) as _,
                Arc::new(tddy_daemon_kernel::now_unix_ms),
            ),
        ));
        // A session's report on its own item is written through the user's routing door
        // (`#queue-truth` 11/12).
        hosted.rpc_handlers.attach_session_reports(Arc::new(
            tddy_work_queue::state_sync::HostSessionReports::new(
                Arc::clone(&shared.queue_sync) as _
            ),
        ));
        // The pull request each work item carries is kept on the item from the host's GitHub
        // inbox (`#queue-truth` 7/12): assignment edits start and stop its sync, and one task
        // drains the inbox events for it. A host with no inbox syncs no pull requests.
        if let (Some(inbox), Some(snapshots)) = (
            hosted.connection_arc.github_inbox(),
            hosted.connection_arc.queue_pr_snapshots(),
        ) {
            let queue_prs =
                super::queue_pr::QueuePrHost::new(Arc::clone(&shared.queue_sync), inbox, snapshots);
            hosted
                .rpc_handlers
                .attach_queue_pr_syncs(Arc::clone(&queue_prs) as _);
            queue_prs.spawn();
            // An assignment made before the last restart is synced again now.
            drop(hosted.rpc_handlers.start_queue_pr_syncs());
        }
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
            &tddy_host_service::host_registry::local_host_sighting(config),
            tddy_host_service::host_registry::now_unix_ms(),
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
                    metrics: self.metrics.clone().map(|metrics| metrics as _),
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
                        as Arc<dyn tddy_host_service::multi_host::EligibleDaemonSource>,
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
                tddy_daemon_kernel::user_paths::sessions_base_for_user(user, Some(&dd))
            })
        };
        // Every project a daemon serves is resolved against *that OS user's own* registry, so
        // this mirrors `sessions_base_resolver` one directory down.
        let projects_dir_resolver: ProjectsDirResolver = {
            let dd = tddy_data_dir.clone();
            Arc::new(move |user: &str| {
                tddy_daemon_kernel::user_paths::projects_path_for_user(user, Some(&dd))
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
