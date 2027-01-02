//! Mounting the session host: the services it is built from, the host itself, and the
//! code-intelligence executors registered against its task registry.

mod git_key_gate;
mod host_readers;
mod open_shared;
mod settling_git_key_gate;

pub use settling_git_key_gate::{AgentSocketFor, SettlingGitKeyGate};

use async_trait::async_trait;
use tokio::sync::broadcast;

use super::build_context::BuildContext;
use super::mount::{Hosted, Mount, Served, Shared};
use super::*;
use crate::runtime::last_run_sweep::sweep_what_the_last_run_left;
use tddy_daemon_kernel::session_notification::SessionNotification;
use tddy_session_activity_api::api::notification_subscriber::SessionNotificationSubscriber;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_session_lifecycle_contract::HostAssembly;

/// Offers the bus a subscriber a host registered on [`RuntimeOptions`]. The bus takes its
/// subscribers by value and sized, while a host holds its own as `Arc<dyn …>`, so the bus gets this
/// forwarder over that `Arc`, and every method is passed through unchanged.
struct RegisteredSubscriber(Arc<dyn SessionNotificationSubscriber>);

#[async_trait]
impl SessionNotificationSubscriber for RegisteredSubscriber {
    fn name(&self) -> &'static str {
        self.0.name()
    }

    fn wants(&self, notification: &SessionNotification) -> bool {
        self.0.wants(notification)
    }

    async fn deliver(&self, notification: &SessionNotification) -> anyhow::Result<()> {
        self.0.deliver(notification).await
    }

    fn client_relay(&self) -> Option<broadcast::Receiver<SessionNotification>> {
        self.0.client_relay()
    }
}

impl BuildContext {
    /// The daemon's operator channel: Telegram's hooks when a bot is configured, the port's null
    /// object otherwise. One channel for both the session host and the notification bus.
    fn operator_channel(&self) -> tddy_daemon_kernel::operator_channel::SharedOperatorChannel {
        match &self.telegram_hooks {
            Some(hooks) => {
                Arc::clone(hooks) as tddy_daemon_kernel::operator_channel::SharedOperatorChannel
            }
            None => Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
        }
    }

    /// Publish every session's agent end on the bus (`#activity-wake` 1/3): the session manager
    /// announces them, and the forwarder names, owns and publishes each — so it reaches the
    /// project notification log and an orchestrator's inbox. Started once the bus exists; the
    /// manager was built before it, which is why the end is a channel and not a callback.
    pub(super) fn forward_agent_ends(&self, mount: &Mount, shared: &Shared) {
        let Some(daemon_os_user) = super::this_process_os_user() else {
            log::warn!(
                target: "tddy_daemon::session_notifications",
                "this process's OS user does not resolve: a session's agent end is not published"
            );
            return;
        };
        tddy_session_lifecycle::session_notifications::forward_agent_ends(
            self.registries.shared_cli_manager.agent_ends(),
            std::sync::Arc::new(tddy_fs::DiskFs),
            Arc::clone(&shared.session_notification_bus),
            Some(self.coding_agents.agents_shared()),
            Arc::clone(&mount.sessions_base_resolver),
            daemon_os_user,
        );
    }

    /// Record every announced agent start and end in its session's directory (`#live-truth` 1/5):
    /// `running` from a start, `ended` from an end the shutdown did not cause — what a restart
    /// reads to never re-attach a session whose agent is gone. Started next to
    /// [`Self::forward_agent_ends`], off the same manager's channels.
    pub(super) fn record_agent_runs(&self, mount: &Mount) {
        let Some(daemon_os_user) = super::this_process_os_user() else {
            log::warn!(
                target: "tddy_daemon::session_notifications",
                "this process's OS user does not resolve: a session's agent run is not recorded"
            );
            return;
        };
        tddy_session_lifecycle::agent_run_records::record_agent_runs(
            self.registries.shared_cli_manager.agent_starts(),
            self.registries.shared_cli_manager.agent_ends(),
            std::sync::Arc::new(tddy_fs::DiskFs),
            Arc::clone(&mount.sessions_base_resolver),
            daemon_os_user,
        );
    }

    pub(super) fn open_served(&self, mount: &Mount, shared: &Shared) -> Served {
        let config = &self.config;
        let tddy_data_dir = &self.identity.keys.tddy_data_dir;
        let user_resolver = &mount.user_resolver;
        let host_registry = &self.identity.keys.host_registry;
        let host_prompts = &shared.host_prompts;
        let livekit_discovery = &mount.livekit_discovery;
        let idle_tracker = &self.idle_tracker;
        let shared_session_rooms = &self.registries.shared_session_rooms;
        // One VM manager for the whole daemon: the VM service (mounted in
        // `mount_vm_entry`) and the host wiring below share it, so a VM started over RPC is the
        // VM the roster lists and the lifecycle resolves.
        let vm_manager = super::mount::build_vm_manager(tddy_data_dir);
        // Built before `DaemonSessionHost` consumes `livekit_discovery`: the host service
        // routes on the same live roster and forwards over the same common room, so both take a
        // handle on the one set of discovery handles rather than each deriving its own.
        let (host_service_impl, host_roster, host_lifecycles) = {
            let mut host_service = tddy_host_service::HostServiceImpl::new(
                config.clone(),
                tddy_data_dir,
                Arc::clone(user_resolver),
                std::sync::Arc::new(tddy_fs::DiskFs),
            )
            .with_filesystem_space(Arc::new(
                tddy_worktree_service::filesystem_space::DfFilesystemSpaceProbe,
            ))
            .with_host_registry(Arc::clone(host_registry))
            .with_host_prompts(Arc::clone(host_prompts))
            // Who holds a token, principal and all: the host prompt handlers answer to the
            // operator's own credential alone (`#key-unlock` 3/7).
            .with_caller_resolver(Arc::clone(&self.identity.caller_resolver));
            // As-user probes and key reads run through the brokered runner: on a
            // supervised host the supervisor spawns them, since this daemon may not
            // become another user itself (#supervised-host 7/7).
            let user_runner = Arc::new(tddy_spawn::brokered_user_runner::BackendUserRunner::new(
                self.options.spawn_backend.clone(),
                std::sync::Arc::new(tddy_fs::DiskFs),
            ));
            #[cfg(unix)]
            tddy_host_service::ssh_agent::set_user_runner(user_runner.clone());
            tddy_session_lifecycle::connection_service::service_util::set_user_shells(
                user_runner.clone(),
            );
            // The ssh-agent a daemon-run git reaches its remote through, as a session host asks
            // for it: it names the lookup's port alone, and the live lookup is injected here.
            tddy_session_lifecycle::connection_service::service_util::set_agent_sockets(Arc::new(
                tddy_host_service::ssh_agent::WellKnownAgentSockets::new(Arc::new(tddy_fs::DiskFs)),
            ));
            host_service = host_readers::with_user_readers(host_service, config, &user_runner);
            if let Some(ref handles) = livekit_discovery {
                host_service = host_service
                    .with_eligible_daemon_source(Arc::clone(&handles.eligible_daemon_source))
                    .with_common_room(tddy_daemon_kernel::peer_forwarding::CommonRoom::new(
                        tddy_daemon_livekit::LiveKitPeerForwarder::new(Arc::clone(
                            &handles.common_room_livekit_room,
                        )),
                        config,
                    ));
            }
            if let Some(ref tracker) = idle_tracker {
                host_service = host_service.with_idle_tracker(tracker.clone());
            }
            if let Some(vaults) = self.identity.credential_vaults.clone() {
                host_service = crate::coder_credential_source::wire_coder(
                    host_service,
                    vaults,
                    Arc::clone(user_resolver),
                    self.registries.shared_cli_manager.tasks(),
                    tddy_daemon_kernel::daemon_identity::local_instance_id_for_config(config),
                );
            }
            let wired = crate::host_roster_wiring::wire_host_roster(
                host_service,
                crate::host_roster_wiring::HostRosterWiring {
                    user_runner: Arc::clone(&user_runner),
                    config: config.clone(),
                    tddy_data_dir: tddy_data_dir.clone(),
                    user_resolver: Arc::clone(user_resolver),
                    sessions_base_resolver: mount.sessions_base_resolver.clone(),
                    eligible_daemon_source: livekit_discovery
                        .as_ref()
                        .map(|handles| Arc::clone(&handles.eligible_daemon_source)),
                    common_room_slot: livekit_discovery
                        .as_ref()
                        .map(|handles| Arc::clone(&handles.common_room_livekit_room)),
                    credential_vaults: self.identity.credential_vaults.clone(),
                    host_registry: Arc::clone(host_registry),
                    task_registry: self.registries.task_registry.clone(),
                    vm_manager: Arc::clone(&vm_manager),
                    session_notification_bus: Arc::clone(&shared.session_notification_bus),
                },
            );
            (Arc::new(wired.host_service), wired.roster, wired.lifecycles)
        };

        // The prompt asker and the daemon git's key gate, built once (`#key-unlock` 1/7, 5/7):
        // the session host asks through the asker, the worktree service and the queue fetch
        // settle through the gate.
        let (askpass_endpoint, git_key_gate) =
            self.askpass_endpoint_and_key_gate(host_prompts, &host_service_impl);

        // The rooms this daemon hosts per worktree, closed by path before a checkout is removed.
        // Injected as the port `tddy-worktree-service` declares rather than the registry itself:
        // a session room is family C and stays in this crate.
        let worktree_service_impl = {
            let mut worktree_service = tddy_worktree_service::WorktreeServiceImpl::new(
                self.git.clone(),
                std::sync::Arc::new(tddy_session_worktree::GitSessionWorktrees {
                    git: self.git.clone(),
                    plumbing: std::sync::Arc::new(tddy_git::GitCli),
                    fs: std::sync::Arc::new(tddy_fs::DiskFs),
                }),
                config.clone(),
                tddy_data_dir.clone(),
                Arc::clone(user_resolver),
                tddy_worktree_service::WorktreeHostPorts {
                    fs: std::sync::Arc::new(tddy_fs::DiskFs),
                    projects: std::sync::Arc::new(
                        tddy_projects::project_storage::FileProjectStore::new(std::sync::Arc::new(
                            tddy_fs::DiskFs,
                        )),
                    ),
                    user_dirs: Arc::new(tddy_daemon_kernel::user_paths::OsUserDirs),
                },
                tddy_daemon_kernel::daemon_identity::local_instance_id_for_config(config),
            )
            .with_session_rooms(
                Arc::clone(shared_session_rooms) as Arc<dyn tddy_daemon_extensions::SessionRooms>
            )
            .with_git_key_gate(Arc::clone(&git_key_gate))
            // A checkout removed, cleaned or restored is recorded on its item (`#queue-truth` 10/12).
            .with_worktree_changes(shared.queue_sync.worktree_changes());
            if let Some(ref tracker) = idle_tracker {
                worktree_service = worktree_service.with_idle_tracker(tracker.clone());
            }
            worktree_service = worktree_service.with_target_shells(
                crate::coder_credential_source::worktree_target_shells(
                    self.identity.credential_vaults.clone(),
                    Arc::clone(user_resolver),
                ),
            );
            Arc::new(worktree_service)
        };
        Served {
            host_service_impl,
            worktree_service_impl,
            askpass_endpoint,
            git_key_gate,
            host_roster,
            host_lifecycles,
            vm_manager,
        }
    }

    pub(super) fn manage_index_daemon(&mut self, config_arc: &Arc<DaemonConfig>) {
        // The warm code-intelligence index, when this daemon was configured to manage one. Its
        // lifecycle is owned here and its *index* is owned by the process itself — the two are
        // split because rust-analyzer's handshake is fixed at spawn and this daemon's registry
        // advertises no client capabilities, so the two cannot share one registry entry (see the
        // PRD, § "A separate process, whose lifecycle the daemon manages"). Nothing is started
        // here: the first request that needs it starts it.
        {
            // The section is an override, not a switch: without it the defaults apply.
            let configured = &config_arc.index_daemon.clone().unwrap_or_default();
            let index_daemon = crate::index_daemon::IndexDaemonRegistry::new(
                crate::index_daemon::IndexDaemonSpawn::from_config(configured),
                self.registries.task_registry.clone(),
            );
            log::info!(
                target: "tddy_daemon::index_daemon",
                "managing an index daemon on {}",
                index_daemon.socket_path().display()
            );
            self.tasks.index_daemon = Some(index_daemon.clone());
            self.index_daemon_registry = Some(index_daemon);
        }
    }

    /// The prompt asker and the daemon git's key gate, built once and shared (`#key-unlock` 1/7,
    /// 5/7) — `runtime/mount_host/git_key_gate.rs`.
    pub(super) fn build_session_host(
        &self,
        mount: &mut Mount,
        shared: &Shared,
        served: &Served,
        askpass_endpoint: Arc<tddy_host_service::askpass::AskpassEndpoint>,
    ) -> anyhow::Result<DaemonSessionHost> {
        let config = &self.config;
        let options = &self.options;
        let tddy_data_dir = &self.identity.keys.tddy_data_dir;
        let sessions_base_resolver = &mount.sessions_base_resolver;
        let user_resolver = mount.user_resolver.clone();
        let livekit_discovery = mount.livekit_discovery.take();
        let shared_cli_manager = &self.registries.shared_cli_manager;
        let shared_session_rooms = &self.registries.shared_session_rooms;
        let shared_session_admissions = &self.registries.shared_session_admissions;
        let room_tokens = &self.identity.keys.room_tokens;
        let livekit_reach = &self.plugins.livekit_reach;
        let terminal_exposure = &self.plugins.terminal_exposure;
        let split_rooms = Arc::clone(&self.plugins.split_rooms);
        let model_registry = &shared.model_registry;
        let session_notification_bus = Arc::clone(&shared.session_notification_bus);
        let session_tokens = &mount.session_tokens;
        // Before the host serves, so nothing of this run is among what they sweep.
        sweep_what_the_last_run_left(config, tddy_data_dir);
        // One registry for the whole host: the launcher binds each headless conversation's approvals
        // into it, and the host answers those approvals through it.
        let approval_routes: Arc<dyn tddy_coding_subagent_api::api::ApprovalRouting> =
            Arc::new(tddy_coding_subagent::ApprovalRoutes::default());
        // The registry `runtime::build` loaded once, shared with Telegram and the reserved-ids step.
        let coding_agents = Arc::clone(&self.coding_agents);
        // Where headless conversations keep their files: the launcher claims them and the host's
        // close removes them.
        let headless_files: Arc<dyn tddy_coding_subagent_api::api::HeadlessConversationFiles> =
            Arc::new(
                tddy_coding_subagent_headless_files::FsHeadlessConversationFiles::new(Arc::new(
                    tddy_fs::DiskFs,
                )),
            );
        // The per-user daemon sockets the supervisor handed over (`user.<os user>`), read before
        // the local socket server is spawned: adopting its own listener clears the `LISTEN_*`
        // variables they are announced in.
        let connection_impl = self.adopt_and_build_connection(
            sessions_base_resolver,
            &user_resolver,
            livekit_discovery,
            &shared.codebase_connections,
            shared_cli_manager,
            coding_agents,
        );

        let connection_impl =
            self.with_the_daemons_coder_credentials(&user_resolver, connection_impl);
        Ok(crate::livekit_host_ports::with_livekit_room_ports(
            connection_impl,
            Arc::clone(shared_session_rooms),
            Arc::clone(shared_session_admissions),
            Arc::clone(room_tokens),
        )
        .with_session_reach(session_reach_of(livekit_reach))
        .with_terminal_exposure(Arc::clone(terminal_exposure))
        // This host's session files, with the recipe manifests a session listing reads each
        // session's context documents from.
        .with_session_files(Arc::new(
            tddy_session_files::host_session_files::SessionFilesOnHost {
                manifests: Arc::new(tddy_workflow_recipes::recipe_resolve::RecipeManifests {
                    worktrees: tddy_session_worktree::git_session_worktree_setup,
                }),
            },
        ))
        // The recipes a managed session's start or resume is driven by.
        .with_workflow_recipes(Arc::new(
            tddy_workflow_recipes::recipe_resolve::RecipeManifests {
                worktrees: tddy_session_worktree::git_session_worktree_setup,
            },
        ))
        // The launch scripts a start or resume on a target reads from the tddy home.
        .with_launch_scripts(Arc::new(tddy_host_roster::LaunchScriptStore::new(
            Arc::new(tddy_fs::DiskFs),
        )))
        // The worktree service's own calculator, so the project-home worktree tools list the same
        // calculation state the Worktrees screen streams.
        .with_worktree_size_calculator(served.worktree_service_impl.worktree_size_calculator())
        // What starts git and drives a target for a session's worktree: removals, loss reads and
        // snapshots.
        .with_host_worktrees(Arc::new(
            tddy_worktree_service::host_worktrees::GitHostWorktrees,
        ))
        // The git sessions' worktrees are cut, read and pushed with; a host without it refuses
        // the work by name.
        .with_host_git(Arc::new(tddy_git::GitCli))
        // What runs a commit, a push and the like on a session's worktree; a host without it
        // refuses them by name.
        .with_session_git_op_runner(Arc::new(
            tddy_worktree_service::host_worktrees::GitHostWorktrees,
        ))
        // What runs and lists the exec tools of sessions; a host without it refuses every tool
        // that would run outside a jail.
        .with_session_tools(tddy_tool_engine::session_tools())
        .with_split_rooms(split_rooms)
        // What keeps each subagent conversation's work in a git worktree of its own, and what keeps
        // a hosted agent clone equal to its session.
        .with_conversation_worktrees(Arc::new(tddy_subagent_worktree::GitConversationWorktrees))
        .with_session_mirrors(Arc::new(tddy_session_sync::GitSessionMirrors))
        .with_model_registry(model_registry.clone())
        // The discovery ports a start resolves its harness profiles and runs its warm-up gate
        // through: the canonical `<tddyhome>/agents` read and the implementation's probes.
        .with_harness_profiles(Arc::new(
            tddy_discovery::harness_profile::DirectoryHarnessProfiles,
        ))
        .with_agent_warmup(Arc::new(tddy_discovery::warmup::WarmupProbes))
        .with_model_loops(Arc::new(tddy_discovery::subagent::SpecializedModelLoops))
        .with_coding_agent_launcher(
            Arc::new(
                tddy_session_lifecycle::coding_agent_launcher::DaemonCodingAgentLauncher::for_daemon(
                    self.daemon_launcher_deps(
                        user_resolver,
                        session_tokens,
                        Arc::clone(&headless_files),
                    ),
                )
                .with_approval_routes(approval_routes.clone()),
            ),
            Arc::new(tddy_coding_subagent::DrivenCodingAgentSessions::new(Arc::new(
                tddy_agent_backend::backend::conversation_drivers::LocalConversationDrivers::new(
                    Arc::new(tddy_fs::DiskFs),
                ),
            ))),
            headless_files,
        )
        // Sessions' usage is evaluated over the files their agents write, on this host's disk.
        .with_usage_accounting(Arc::new(tddy_usage::FileUsage::new(Arc::new(
            tddy_fs::DiskFs,
        ))))
        .with_session_notification_bus(session_notification_bus)
        .with_remote_hook_followers(shared.target_hook_followers.clone())
        .with_project_notification_log(shared.project_notification_log.clone())
        .with_session_tokens(session_tokens.clone())
        .with_askpass_endpoint(askpass_endpoint)
        .with_key_settler(Arc::new(tddy_ssh_key::SshKeyLoader))
        .with_git_key_gate(Arc::clone(&served.git_key_gate))
        .with_approval_routes(approval_routes)
        .with_agent_tool_sockets(Arc::clone(&self.agent_tool_sockets))
        // The host-session service rides the merged per-user daemon socket (#agent-tools
        // 31/32): an embedded host keeps binding its own host sockets, as its runtime serves
        // its one socket itself.
        .with_host_sessions_merged(options.host != RuntimeHost::Embedded))
    }

    fn with_the_daemons_coder_credentials(
        &self,
        user_resolver: &tddy_daemon_kernel::SessionUserResolver,
        connection_impl: DaemonSessionHost,
    ) -> DaemonSessionHost {
        match self.identity.credential_vaults.clone() {
            Some(vaults) => connection_impl.with_coder_credentials(
                crate::coder_credential_source::coder_credential_source(
                    vaults,
                    Arc::clone(user_resolver),
                ),
            ),
            None => connection_impl,
        }
    }

    fn daemon_launcher_deps(
        &self,
        user_resolver: tddy_daemon_kernel::SessionUserResolver,
        session_tokens: &tddy_daemon_auth_session_tokens::SessionTokens,
        headless_files: Arc<dyn tddy_coding_subagent_api::api::HeadlessConversationFiles>,
    ) -> tddy_session_lifecycle::coding_agent_launcher::DaemonLauncherDeps {
        tddy_session_lifecycle::coding_agent_launcher::DaemonLauncherDeps {
            config: self.config.clone(),
            tddy_data_dir: self.identity.keys.tddy_data_dir.clone(),
            spawn_backend: self.options.spawn_backend.clone(),
            vaults: self
                .identity
                .credential_vaults
                .clone()
                .map(|vaults| vaults as _),
            user_resolver,
            tokens: Some(session_tokens.clone()),
            agent_tool_sockets: Arc::clone(&self.agent_tool_sockets),
            fs: Arc::new(tddy_fs::DiskFs),
            git: crate::runtime::git_resolver(),
            headless_files,
            coding_agents: Arc::clone(&self.coding_agents),
        }
    }

    fn adopt_and_build_connection(
        &self,
        sessions_base_resolver: &tddy_daemon_kernel::SessionsBaseResolver,
        user_resolver: &tddy_daemon_kernel::SessionUserResolver,
        livekit_discovery: Option<
            tddy_daemon_livekit::livekit_peer_discovery::LiveKitDiscoveryHandles,
        >,
        codebase_connections: &Arc<
            tddy_session_activity::codebase_connection::CodebaseConnectionWatcher,
        >,
        shared_cli_manager: &Arc<tddy_session_lifecycle::CliSessionManager>,
        coding_agents: Arc<tddy_agent_launch::spec_launch::HostCodingAgents>,
    ) -> DaemonSessionHost {
        self.agent_tool_sockets.adopt_inherited(
            tddy_daemon_kernel::agent_tool_sockets::adopt_user_sockets_from_environment(
                &tddy_fs::DiskFs,
            ),
        );
        self.build_connection_impl(
            sessions_base_resolver,
            user_resolver,
            livekit_discovery,
            codebase_connections,
            shared_cli_manager,
            coding_agents,
        )
    }

    fn build_connection_impl(
        &self,
        sessions_base_resolver: &tddy_daemon_kernel::SessionsBaseResolver,
        user_resolver: &tddy_daemon_kernel::SessionUserResolver,
        livekit_discovery: Option<
            tddy_daemon_livekit::livekit_peer_discovery::LiveKitDiscoveryHandles,
        >,
        codebase_connections: &Arc<
            tddy_session_activity::codebase_connection::CodebaseConnectionWatcher,
        >,
        shared_cli_manager: &Arc<tddy_session_lifecycle::CliSessionManager>,
        coding_agents: Arc<tddy_agent_launch::spec_launch::HostCodingAgents>,
    ) -> DaemonSessionHost {
        let config = &self.config;
        let options = &self.options;
        let tddy_data_dir = &self.identity.keys.tddy_data_dir;
        // Cross-user PTY spawns go through the supervisor: the manager is handed what opens them
        // here, beside every other surface that already carries the backend, so a supervised
        // session starts as its OS user instead of refusing with `CannotBecomeUser`.
        shared_cli_manager.set_user_terminals(std::sync::Arc::new(
            tddy_spawn::supervisor_pty::SupervisorTerminals::new(
                options.spawn_backend.clone(),
                std::sync::Arc::new(tddy_fs::DiskFs),
            ),
        ));
        let sandbox_ports = std::sync::Arc::new(tddy_sandbox::SandboxEffects).ports();
        // Declared tools resolve from `<tddyhome>/tools`, against this process, at each jail start.
        let workspace_sandboxes =
            tddy_daemon_sandbox::workspace_tool_sandbox::JailedWorkspaceSandboxProvisioner::new(
                std::sync::Arc::new(tddy_fs::DiskFs),
                tddy_data_dir.join("tools"),
                std::sync::Arc::new(tddy_actions::tool::ProcessToolHost::new(
                    std::sync::Arc::new(tddy_fs::DiskFs),
                )),
                sandbox_ports.clone(),
            );
        tddy_session_lifecycle::connection_service::DaemonSessionHost::new(
            std::sync::Arc::new(tddy_fs::DiskFs),
            config.clone(),
            sessions_base_resolver.clone(),
            tddy_data_dir.to_owned(),
            user_resolver.clone(),
            options.spawn_client.clone(),
            options.spawn_backend.clone(),
            tddy_daemon_livekit::peer_routing::peer_routing_over_with(
                config,
                livekit_discovery,
                Some(Arc::clone(codebase_connections) as _),
            ),
            self.operator_channel(),
            Arc::clone(shared_cli_manager),
            coding_agents,
            HostAssembly {
                sandbox: sandbox_ports,
                git: crate::runtime::git_resolver(),
                framing: tddy_stdio::framing(),
                ptys: std::sync::Arc::new(tddy_pty::NativePtySpawner),
            },
        )
        .with_ssh_shells(std::sync::Arc::new(tddy_remote_shell::OpenSshShells))
        // A Local gh project's identity and token come from the `gh` on the spawned child's `PATH`.
        .with_github_cli(tddy_host_service::GithubCli::on_spawn_child_path(
            std::sync::Arc::new(tddy_fs::DiskFs),
            std::sync::Arc::new(tddy_spawn::brokered_user_runner::BackendUserRunner::new(
                options.spawn_backend.clone(),
                std::sync::Arc::new(tddy_fs::DiskFs),
            )),
        ))
        .with_workspace_sandbox_provisioner(std::sync::Arc::new(workspace_sandboxes))
        // A commit identity a vault record lacks is asked of GitHub.
        .with_account_identity_probe(super::github_ports::account_identity_probe(
            std::sync::Arc::new(tddy_fs::DiskFs),
        ))
    }

    pub(super) fn install_session_host(
        &mut self,
        mut connection_impl: DaemonSessionHost,
    ) -> Hosted {
        let idle_tracker = &self.idle_tracker;
        let shared_session_admissions = &self.registries.shared_session_admissions;
        if let Some(ref tracker) = idle_tracker {
            connection_impl = connection_impl.with_idle_tracker(tracker.clone());
        }
        // After the idle tracker, which the service keeps: a demo VM call counts as activity of a
        // relay daemon. The same service, and so one VM table, is what every transport serves.
        let demo_vm = super::mount_demo_vm::demo_vm_service(&connection_impl);
        connection_impl = connection_impl.with_demo_vm(Arc::new(
            tddy_service::proto::demo_vm::DemoVmServiceServer::from_arc(Arc::clone(&demo_vm)),
        ));
        if let Some(vaults) = self.identity.credential_vaults.clone() {
            tddy_daemon_auth::vault_lifetimes::spawn_credential_sweep(&vaults);
            // The launch gate's vault prompt shares the throttle the auth entries gate
            // `UnlockVault` through, so a wrong passphrase typed into either counts against the
            // same backoff (`#vault-prompt` 3/5). The label is the durable base instance id the
            // operator knows this daemon by, never the per-run routing id.
            let gate = tddy_accounts::DaemonVaultGate::new(
                vaults.clone(),
                self.identity.unlock_throttle.clone(),
                tddy_daemon_kernel::daemon_identity::local_base_instance_id_for_config(
                    &self.config,
                ),
            );
            connection_impl = connection_impl
                .with_credential_vaults(vaults)
                .with_vault_gate(Arc::new(gate));
        }
        // What a running session settles its owner's locked vault with before its agent's
        // `github-token`, a resume, or a work-queue git tool reads it (`#vault-prompt` 5/5):
        // the gate above, asking through the installed askpass endpoint.
        connection_impl = connection_impl.install_session_vault_settle();
        // The families served above the host are built from it and installed on it **last**:
        // they share its `Arc`s, so a `with_*` after this line would leave them holding the value
        // it replaced (`tddy_daemon_rpc::families`).
        let (connection_impl, rpc_handlers) =
            tddy_daemon_rpc::RpcHandlers::install(connection_impl);
        // Share one instance across transports: the LiveKit/HTTP RpcService server and the
        // local Unix-domain-socket tonic server both reference the same Arc, so a session
        // started over the socket is visible over every other transport.
        let connection_arc = Arc::new(connection_impl);
        connection_arc.install_sandbox_rpc_bridge();
        self.bind_late_bound_ports(&connection_arc);
        // Fill the slot the metrics sampler's task-count closure reads (the store was opened
        // before this host existed).
        let _ = self.session_host_slot.set(Arc::clone(&connection_arc));
        self.session_host = Some(Arc::clone(&connection_arc));
        // And the tmux agents the last run left alive are attached again through it.
        self.tasks.tmux_tab_reattach = Some(Arc::clone(&connection_arc));
        // The watchdog that captures a session gone quiet mid-turn (`#hard-stop` 4/5): off when
        // the config turns it off, aborted at shutdown before the children are reaped.
        self.tasks.freeze_watchdog = Some((
            Arc::clone(&connection_arc),
            connection_arc.config().freeze_watchdog.clone(),
        ));
        // The admission registry is shared with the SessionAdmissionService served on the
        // common room (PRD § "What attach does" step 3); capture it before `connection_arc`
        // moves into the ConnectionServiceServer below.
        let session_admissions = Arc::clone(shared_session_admissions);
        Hosted {
            connection_arc,
            demo_vm,
            rpc_handlers,
            task_registry: self.registries.task_registry.clone(),
            session_admissions,
        }
    }

    /// The surfaces built before the host hold late-bound ports; this is where they reach it.
    fn bind_late_bound_ports(&self, host: &Arc<DaemonSessionHost>) {
        // Telegram and the remote-git service read the live set (terminals and sandboxes) through
        // this.
        self.registries
            .held_sessions
            .bind(Arc::new(host.terminal_sessions()));
        // The satellites hold the late-bound session starter; this is where it reaches the host's
        // generic start.
        if let Err(refused) = self.registries.session_starter.bind(Arc::new(
            tddy_session_lifecycle::connection_service::operator_session_starter::HostSessionStarter::new(
                Arc::clone(host),
            ),
        )) {
            log::error!(target: "tddy_daemon", "session starter not bound: {}", refused.message);
        }
    }

    pub(super) fn register_code_intelligence(&mut self, task_registry: &tddy_task::TaskRegistry) {
        let index_daemon_registry = &self.index_daemon_registry;
        // Register the build-catalog provider so a populated session catalog includes the
        // repository's `BUILD.yaml` targets (discovery through the engine the daemon runs;
        // `tddy-session-catalog` owns only the port).
        tddy_session_catalog::register_build_catalog_provider(tddy_bsp::build_catalog_provider(
            std::sync::Arc::new(tddy_build::TddyBuildEngine::plain(
                std::sync::Arc::new(tddy_fs::DiskFs),
                std::sync::Arc::new(tddy_task::TaskRegistryFactory),
                std::sync::Arc::new(tddy_actions::ProcessRuntime),
                std::sync::Arc::new(tddy_actions::tool::ProcessToolHost::new(
                    std::sync::Arc::new(tddy_fs::DiskFs),
                )),
            )),
            std::sync::Arc::new(tddy_build_plugins::plugin_registry()),
        ));

        // Reusable-LSP executor: a Rust-only executor sharing this daemon's task registry,
        // so `Lsp*` tool calls (relayed through tddy-tool-engine) resolve to a real, reused
        // language server; the loop that reaps servers left idle is the host's to start.
        //
        // With an `index_daemon:` section the session's `Lsp*` tools ask the managed index instead
        // (the registry above), so no second rust-analyzer is started; this executor then answers
        // nothing and its registry, which the reaper drives, stays empty.
        let lsp_registry = tddy_lsp::LspRegistry::new(
            tddy_lsp::LspAllowList::rust_only(),
            std::sync::Arc::new(task_registry.clone()) as std::sync::Arc<dyn tddy_task::Tasks>,
            Duration::from_secs(300),
        );
        let lsp_executor = tddy_lsp_executor::TddyLspExecutor::with_fs(
            tddy_lsp::LspAllowList::rust_only(),
            std::sync::Arc::new(lsp_registry.clone()),
            std::sync::Arc::new(tddy_fs::DiskFs),
            // The engine the daemon runs its builds with, serving the lsp executor's
            // target resolution.
            std::sync::Arc::new(tddy_build::TddyBuildEngine::plain(
                std::sync::Arc::new(tddy_fs::DiskFs),
                std::sync::Arc::new(tddy_task::TaskRegistryFactory),
                std::sync::Arc::new(tddy_actions::ProcessRuntime),
                std::sync::Arc::new(tddy_actions::tool::ProcessToolHost::new(
                    std::sync::Arc::new(tddy_fs::DiskFs),
                )),
            )),
        );
        self.tasks.lsp_idle_reaper = Some(lsp_registry);
        let index_channel = index_daemon_registry.clone().map(|registry| {
            Arc::new(registry) as Arc<dyn tddy_lsp_executor::index_backed::IndexChannel>
        });
        // The same index answers the session's `restructure_*` tools. Without `index_daemon:`
        // nothing is registered, so the tools are not advertised to any session.
        if let Some(index_channel) = index_channel.clone() {
            let restructure = Arc::new(
                tddy_lsp_executor::restructure_via_index::IndexRestructureExecutor::new(
                    index_channel,
                ),
            );
            // The relay (which decides what a session is offered) and the tool engine (which
            // answers the call) are given the same executor.
            tddy_core::toolcall::restructure::register_restructure_executor(restructure.clone());
            tddy_tool_engine::register_restructure_executor(restructure);
        }
        // These tools answer for a Rust workspace alone: the executor has never been handed the
        // host's extension languages.
        let managed_index =
            index_channel.map(|channel| tddy_lsp_executor::index_backed::ManagedIndex {
                channel,
                workspaces: Arc::new(tddy_index_daemon::HostIndexedWorkspaces::rust_only(
                    Arc::new(tddy_fs::DiskFs),
                )),
            });
        let lsp = tddy_lsp_executor::index_backed::select_lsp_executor(
            std::sync::Arc::new(tddy_fs::DiskFs),
            managed_index,
            Arc::new(lsp_executor),
        );
        tddy_core::toolcall::lsp::register_lsp_executor(lsp.clone());
        tddy_tool_engine::register_lsp_executor(lsp);
    }
}

fn session_reach_of(
    livekit_reach: &Arc<tddy_daemon_livekit::LiveKitSessionReach>,
) -> Arc<dyn tddy_daemon_extensions::SessionReach + 'static> {
    Arc::clone(livekit_reach) as Arc<dyn tddy_daemon_extensions::SessionReach>
}
