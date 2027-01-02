//! The host state an RPC-family handler above this crate is built from.
//!
//! `tddy-daemon-rpc` builds each family's handler with `from_host(&DaemonSessionHost)`, holding
//! only the fields that family reads. These hand those fields out: the shared ones (`Arc`s, and
//! components built on them) as clones of the same handle, so a handler talks to the peers, spawn
//! client, common room, registry, token store, idle tracker, task registry and jails the host does
//! rather than to copies of them.

use std::path::Path;
use std::sync::Arc;

use tddy_changeset_api::api::session_names::SessionNames;
use tddy_daemon_kernel::session_notification::SessionNotification;
use tddy_model_registry_api::api::assistants::RegistryAssistants;
use tddy_session_activity::session_records::HostSessionRecords;
use tddy_session_activity_api::api::codebase_host_reports::CodebaseHostWatch;
use tddy_session_activity_api::api::notification_publisher::NotificationPublisher;
use tddy_session_activity_api::api::session_records::SessionRecords;
use tddy_session_files_api::api::host_documents::HostDocuments;
use tddy_session_files_api::api::host_session_files::LaunchFilesHost;
use tddy_session_files_api::api::launch_session_files::LaunchSessionFiles;
use tddy_session_files_api::api::session_files::SessionFileStores;
use tddy_session_worktree_api::api::session_worktree_git::SessionWorktreeGit;
use tddy_spawn::spawn_worker::SpawnClient;
use tddy_toolcall_api::api::lsp::LspExecutorLookup;

use super::agent_host_callbacks::AgentRoster;
use super::launch_ports::{LaunchSessions, OperatorAskers};
use super::local_exec_tools::LocalExecToolsPorts;
use super::split_ports::SplitSessions;
use super::{DaemonSessionHost, LocalExecTools};
use crate::config::DaemonConfig;
use crate::multi_host::EligibleDaemonSource;
use crate::peer_routing::PeerRouting;
use crate::presenter_observer_task::presenter_observer_spawn::PresenterObserverDeps;
use crate::relay_idle::RpcActivity;

impl DaemonSessionHost {
    /// The daemon's configuration.
    #[must_use]
    pub fn config(&self) -> &DaemonConfig {
        &self.config
    }

    /// Maps a caller's session token to their GitHub login.
    #[must_use]
    pub fn user_resolver(&self) -> tddy_daemon_kernel::SessionUserResolver {
        Arc::clone(&self.user_resolver)
    }

    /// This daemon's session-token signer, or `None` on a daemon that signs nothing. What a task
    /// acting for a person long after their call (an armed schedule's watcher, `#workqueue` 14/14)
    /// signs a fresh short-lived token with at every use, rather than holding one that expires.
    #[must_use]
    pub fn session_token_signer(&self) -> Option<tddy_github_session_token::SessionTokenSigner> {
        self.installs
            .session_tokens
            .as_ref()
            .map(|tokens| tokens.signer().clone())
    }

    /// The tokens this daemon signs and verifies with, or `None` on a daemon that signs nothing:
    /// what a relay call to a peer is minted with, and a peer's is verified with (n5).
    #[must_use]
    pub fn session_tokens(&self) -> Option<tddy_daemon_auth_session_tokens::SessionTokens> {
        self.installs.session_tokens.clone()
    }

    /// The daemon's data root — the parent of every user's sessions and projects.
    #[must_use]
    pub fn tddy_data_dir(&self) -> &Path {
        &self.tddy_data_dir
    }

    /// Where a user's sessions, projects and repositories live, for a handler sharing this host's
    /// state.
    #[must_use]
    pub fn user_dirs(&self) -> Arc<dyn tddy_daemon_kernel_api::api::UserDirs> {
        Arc::new(tddy_daemon_kernel::user_paths::OsUserDirs)
    }

    /// Where this host stages pre-session uploads — the root `UploadStagedAttachmentChunk`
    /// writes into, and a work item's attach fetches a staged file from.
    #[must_use]
    pub fn staging_base_dir(&self) -> std::path::PathBuf {
        self.staging_base_dir.clone()
    }

    /// The peer daemons this one may route a request to, and their project rows.
    #[must_use]
    pub fn eligible_daemon_source(&self) -> Arc<dyn EligibleDaemonSource> {
        Arc::clone(self.peer_routing.eligible_daemon_source())
    }

    /// The forked spawn worker, when this daemon runs one.
    #[must_use]
    pub fn spawn_client(&self) -> Option<Arc<SpawnClient>> {
        self.spawn_client.clone()
    }

    /// The privileged spawn backend this daemon was started with.
    #[must_use]
    pub fn spawn_backend(&self) -> tddy_spawn::supervisor_client::SpawnBackendChoice {
        self.spawn_backend.clone()
    }

    /// The common-room LiveKit slot a request is forwarded to a peer through, when configured.
    #[must_use]
    pub fn common_room_livekit_room(
        &self,
    ) -> Option<tddy_daemon_kernel::peer_forwarding::CommonRoom> {
        self.peer_routing.common_room_livekit_room().cloned()
    }

    /// This daemon's model registry — the assistants an agent id may resolve to — when one is wired.
    #[must_use]
    pub fn model_registry(&self) -> Option<Arc<dyn RegistryAssistants>> {
        self.installs.model_registry.clone()
    }

    /// The credential vaults an operator's GitHub token is read from when a PR status is looked up
    /// on their behalf, when they are wired.
    #[must_use]
    pub fn credential_vaults(
        &self,
    ) -> Option<Arc<dyn tddy_credentials_api::api::CredentialVaults>> {
        self.installs.credential_vaults.clone()
    }

    /// What asks GitHub who a token belongs to on this host, for a handler sharing this host's
    /// state; `None` when nothing was installed.
    #[must_use]
    pub fn account_identity_probe(
        &self,
    ) -> Option<tddy_agent_launch::session_acting_identity::AccountIdentityProbe> {
        self.installs.account_identity_probe.clone()
    }

    /// The `gh` this host asks for a Local gh project's identity and token, for a handler sharing
    /// this host's state.
    #[must_use]
    pub fn github_cli(&self) -> tddy_host_service::GithubCli {
        self.github_cli.clone()
    }

    /// The git this host runs, resolved each time one is needed, for a handler sharing this host's
    /// state.
    #[must_use]
    pub fn git(&self) -> tddy_git_exec_contract::GitResolver {
        Arc::clone(&self.git)
    }

    /// What a Coder target's account is read from, for a handler sharing this host's state.
    #[must_use]
    pub fn coder_credentials(
        &self,
    ) -> Arc<dyn tddy_host_service::coder_workspaces::CoderCredentialSource> {
        Arc::clone(&self.ports.coder_credentials)
    }

    /// The idle tracker this host bumps on every RPC, shared rather than copied, so a handler's
    /// calls keep the same relay alive the host's own do.
    #[must_use]
    pub fn rpc_activity(&self) -> RpcActivity {
        self.registries.rpc_activity.clone()
    }

    /// How this host routes an addressed request to a peer — the same roster and common-room slot,
    /// so a handler forwards to the daemons the host sees.
    #[must_use]
    pub fn peer_routing(&self) -> PeerRouting {
        self.peer_routing.clone()
    }

    /// Where this host runs an exec tool: the same task registry, jails and hosted clones, so a
    /// tool a handler runs is one the rest of the daemon can see.
    #[must_use]
    pub fn local_exec_tools(&self) -> LocalExecTools {
        LocalExecTools::new(LocalExecToolsPorts {
            task_registry: self.task_registry.clone(),
            workspace_sandboxes: Arc::clone(&self.workspace_sandboxes),
            workspace_sandbox_provisioner: Arc::clone(&self.workspace_sandbox_provisioner),
            jail_relaunch: Arc::clone(&self.registries.jail_relaunch),
            hosted_agent_clones: Arc::clone(&self.registries.hosted_agent_clones),
            user_shells: Arc::new(super::local_exec_tools::BackendUserToolShells::new(
                self.spawn_backend(),
                Arc::clone(&self.fs),
            )),
            ssh_shells: self.installs.ssh_shells.clone(),
            git: self.git(),
            fs: Arc::clone(&self.fs),
        })
        .with_conversation_worktrees(self.installs.conversation_worktrees.clone())
    }

    /// The fields the demo-VM RPCs read, shared with this host (the VM table and idle tracker are
    /// the same handles) so a service built from them acts on the host's own VMs.
    pub fn demo_vm_service_state(&self) -> super::activity_hub::DemoVmState {
        super::activity_hub::DemoVmState {
            demo_vm_state: Arc::clone(&self.demo_vm_state),
            tddy_data_dir: self.tddy_data_dir.clone(),
            user_resolver: Arc::clone(&self.user_resolver),
            rpc_activity: self.registries.rpc_activity.clone(),
            config: self.config.clone(),
            demo_plans: self.ports.demo_plans.clone(),
            vm: self.ports.demo_vm.clone(),
        }
    }

    /// The fields the presenter observer reads, shared with this host (the channel and the bus are
    /// the same handles).
    pub(crate) fn presenter_observer_deps(&self) -> PresenterObserverDeps {
        PresenterObserverDeps {
            fs: std::sync::Arc::clone(&self.fs),
            tddy_data_dir: self.tddy_data_dir.clone(),
            user_dirs: self.user_dirs(),
            operator_channel: self.operator_channel.clone(),
            session_notification_bus: self.installs.session_notification_bus.clone(),
        }
    }

    /// This host's session records, over its filesystem and its coding agents: what the launch and
    /// split topics ask of a sessions directory.
    #[must_use]
    pub fn session_records(&self) -> Arc<dyn SessionRecords> {
        Arc::new(HostSessionRecords::new(
            Arc::clone(&self.fs),
            Some(self.launch_coding_agents().agents_shared()),
        ))
    }

    /// Names the sessions recorded on this host.
    #[must_use]
    pub fn session_names(&self) -> Arc<dyn SessionNames> {
        Arc::new(tddy_core::session_display_name::RecordedSessionNames {
            fs: Arc::clone(&self.fs),
        })
    }

    /// The git work on this host's session worktrees, reading their records over its filesystem.
    #[must_use]
    pub fn session_worktree_git(&self) -> Arc<dyn SessionWorktreeGit> {
        Arc::new(tddy_core::session_worktree_git::HostSessionWorktreeGit {
            fs: Arc::clone(&self.fs),
        })
    }

    /// Finds the language-server executor registered in this process, asked at each call because
    /// it is registered after the handlers are built.
    #[must_use]
    pub fn lsp_executor_lookup(&self) -> LspExecutorLookup {
        Arc::new(tddy_core::toolcall::lsp::lsp_executor)
    }

    /// This host's documents, resolved and deleted over its filesystem.
    #[must_use]
    pub fn host_documents(&self) -> Arc<dyn HostDocuments> {
        self.ports
            .session_files
            .host_documents(Arc::clone(&self.fs))
    }

    /// The session files of this host's sessions, over its filesystem.
    #[must_use]
    pub fn session_file_stores(&self) -> Arc<dyn SessionFileStores> {
        self.ports
            .session_files
            .session_file_stores(Arc::clone(&self.fs))
    }

    /// What the launch and split topics materialize attachments through, over this host's fields.
    fn host_session_files(&self) -> Arc<dyn LaunchSessionFiles> {
        self.ports.session_files.launch_files(LaunchFilesHost {
            config: self.config.clone(),
            tddy_data_dir: self.tddy_data_dir.clone(),
            staging_base_dir: self.staging_base_dir.clone(),
            peer_routing: self.peer_routing.clone(),
            fs: Arc::clone(&self.fs),
            git: self.git(),
            projects: self.project_store(),
            worktree_files: self.worktree_files(),
        })
    }

    /// The project registry this host keeps on its filesystem.
    pub(crate) fn project_store(
        &self,
    ) -> std::sync::Arc<tddy_projects::project_storage::FileProjectStore> {
        std::sync::Arc::new(tddy_projects::project_storage::FileProjectStore::new(
            std::sync::Arc::clone(&self.fs),
        ))
    }

    /// The same fields, owned, plus this host's callbacks: the handle the agent topic's methods
    /// live on, for the places a borrowed state cannot go (a task, a `'static` closure).
    ///
    /// Built per call. The callbacks are a clone of this host, whose every mutable field is behind
    /// an `Arc`.
    pub(crate) fn agent_roster(&self) -> AgentRoster {
        AgentRoster {
            git: self.git(),
            fs: std::sync::Arc::clone(&self.fs),
            projects: self.project_store(),
            remote_git_repo_path: tddy_daemon_kernel_config::resolve_remote_git_repo_path(),
            config: self.config.clone(),
            tddy_data_dir: self.tddy_data_dir.clone(),
            user_dirs: self.user_dirs(),
            user_resolver: self.user_resolver.clone(),
            peer_routing: self.peer_routing.clone(),
            room_directory: Arc::clone(&self.ports.room_directory),
            session_rooms: Arc::clone(&self.ports.session_rooms),
            room_broadcast: Arc::clone(&self.ports.room_broadcast),
            room_tokens: Arc::clone(&self.ports.room_tokens),
            room_connector: Arc::clone(&self.ports.room_connector),
            session_agent_rosters: Arc::clone(&self.session_agent_rosters),
            session_agent_clones: Arc::clone(&self.session_agent_clones),
            hosted_agent_clones: Arc::clone(&self.registries.hosted_agent_clones),
            roster_keepalive_interval: self.roster_keepalive_interval,
            session_admissions: Arc::clone(&self.ports.session_admissions),
            model_registry: self.installs.model_registry.clone(),
            coding_agent_launcher: self.installs.coding_agent_starter.clone(),
            usage: self.installs.usage.clone(),
            coding_agents: self.launch_coding_agents().agents_shared(),
            host: Arc::new(self.clone()),
            conversation_worktrees: self.installs.conversation_worktrees.clone(),
            session_mirrors: self.installs.session_mirrors.clone(),
            model_loops: self.installs.model_loops.clone(),
        }
    }

    /// The split topic's fields, owned, plus this host's callbacks: the handle the split topic's
    /// methods live on, for the places a borrowed state cannot go.
    ///
    /// Built per call, like [`Self::agent_roster`]. The callbacks are a clone of this host, whose
    /// every mutable field is behind an `Arc`.
    pub fn split_sessions(&self) -> SplitSessions {
        SplitSessions {
            git: self.git(),
            worktrees: self.installs.host_worktrees.clone(),
            fs: std::sync::Arc::clone(&self.fs),
            projects: self.project_store(),
            config: self.config.clone(),
            toolchain: tddy_spawn::toolchain::toolchain(&self.config),
            tddy_data_dir: self.tddy_data_dir.clone(),
            user_dirs: self.user_dirs(),
            session_files: self.host_session_files(),
            peer_routing: self.peer_routing.clone(),
            split_rooms: Arc::clone(&self.ports.split_rooms),
            reachable_sessions: Arc::new(self.clone()),
            workspace_jails: Arc::new(
                tddy_daemon_sandbox::workspace_jails::HostWorkspaceJails::new(
                    Arc::clone(&self.workspace_sandboxes),
                    Arc::clone(&self.workspace_sandbox_provisioner),
                ),
            ),
            context_dirs: self.ports.session_files.context_dirs(
                Arc::clone(&self.fs),
                Arc::clone(&self.sandbox_ports.context_tree),
            ),
            cli_manager: Arc::clone(&self.cli_manager),
            agent_binary: {
                let agents = self.launch_coding_agents();
                Arc::new(move |agent_id: &str| {
                    agents
                        .resolve(agent_id, None)
                        .map(|agent| agent.tool.binary.to_string_lossy().into_owned())
                        .map_err(|e| tddy_rpc::Status::failed_precondition(e.to_string()))
                })
            },
            session_tokens: self.installs.session_tokens.clone(),
            coding_agents: self.launch_coding_agents().agents_shared(),
            session_pointers: Arc::new(
                tddy_agent_launch::split_session_pointers::HostSplitSessionPointers {
                    fs: std::sync::Arc::clone(&self.fs),
                },
            ),
            agent_roster: self.agent_roster(),
            agent_tool_sockets: self.agent_tool_sockets.clone(),
            codebase_connections: self
                .codebase_watcher()
                .map(|watcher| watcher as Arc<dyn CodebaseHostWatch>),
            session_records: self.session_records(),
            host: Arc::new(self.clone()),
        }
    }

    /// The launch topic's fields, owned, plus this host's callbacks: the handle the launch topic's
    /// methods live on, for the places a borrowed state cannot go.
    ///
    /// Built per call, like [`Self::agent_roster`]. The callbacks are a clone of this host, whose
    /// every mutable field is behind an `Arc`.
    pub(crate) fn launch_sessions(&self) -> LaunchSessions {
        LaunchSessions {
            git: self.git(),
            config: self.config.clone(),
            sandbox_ports: self.sandbox_ports.clone(),
            tddy_data_dir: self.tddy_data_dir.clone(),
            staging_base_dir: self.staging_base_dir.clone(),
            peer_routing: self.peer_routing.clone(),
            cli_manager: Arc::clone(&self.cli_manager),
            sandbox_manager: Arc::clone(&self.sandbox_manager),
            task_registry: self.task_registry.clone(),
            host_session_sockets: Arc::clone(&self.host_session_sockets),
            agent_tool_sockets: Arc::clone(&self.agent_tool_sockets),
            agent_activity_hub: Arc::clone(&self.registries.agent_activity_hub),
            agent_roster: self.agent_roster(),
            split_sessions: self.split_sessions(),
            presenter_observers: Arc::new(self.presenter_observer_deps()),
            session_records: self.session_records(),
            user_resolver: self.user_resolver.clone(),
            spawn_client: self.spawn_client.clone(),
            spawn_backend: self.spawn_backend.clone(),
            askpass: self.installs.askpass.clone().map(OperatorAskers::of),
            workspace_sandboxes: Arc::clone(&self.workspace_sandboxes),
            rpc_activity: self.registries.rpc_activity.clone(),
            session_agent_inference: Arc::clone(&self.registries.session_agent_inference),
            session_rooms: Arc::clone(&self.ports.session_rooms),
            hosted_agent_clones: Arc::clone(&self.registries.hosted_agent_clones),
            session_admissions: Arc::clone(&self.ports.session_admissions),
            coding_agents: self.launch_coding_agents(),
            host: Arc::new(self.clone()),
            session_files: self.host_session_files(),
            session_reach: Arc::clone(&self.ports.session_reach),
            reachable_sessions: Arc::new(self.clone()),
            remote_hook_followers: self.registries.remote_hook_followers.clone(),
            hook_report_delivery: Some(Arc::new(crate::connection_service::svc_activity_ports::hook_delivery::ActivityHookDelivery {
                host: self.clone(),
            })),
            coder_credentials: self.coder_credentials(),
            launch_scripts: self.ports.launch_scripts.clone(),
            harness_profiles: Arc::clone(&self.ports.harness_profiles),
            agent_warmup: Arc::clone(&self.ports.agent_warmup),
            semantic_indexer: Arc::clone(&self.ports.semantic_indexer),
            tab_jails: Arc::clone(&self.registries.tab_jails),
            tab_jail_spawn: self.installs.tab_jail_spawn.clone(),
            tab_target_shell: self.installs.tab_target_shell.clone(),
            login_shells: self.installs.login_shells.clone(),
            project_cloner: self.installs.project_cloner.clone(),
            worktree_cut: self.installs.worktree_cut.clone(),
            conversation_worktrees: self.installs.conversation_worktrees.clone(),
            session_git_op_runner: self.installs.session_git_op_runner.clone(),
            worktrees: self.installs.host_worktrees.clone(),
            host_git: self.installs.host_git.clone(),
            workflow_recipes: self.ports.workflow_recipes.clone(),
            start_clock: self
                .installs
                .start_clock
                .clone()
                .unwrap_or_else(|| Arc::new(tddy_agent_launch::start_deadline::RuntimeStartClock)),
            session_tabs: Arc::new(self.clone()),
            session_closes: Arc::clone(&self.registries.session_closes) as _,
            metrics: self.metrics(),
            capturer: Arc::clone(&self.ports.agent_capturer),
            fs: Arc::clone(&self.fs),
            session_list_feeds: Arc::clone(&self.registries.session_list_feeds),
            session_notification_bus: self
                .installs
                .session_notification_bus
                .clone()
                .map(|bus| bus as Arc<dyn NotificationPublisher<SessionNotification>>),
            vaults: self.installs.credential_vaults.clone(),
            vault_gate: self.installs.vault_gate.clone(),
            session_vault_settle: self.installs.session_vault_settle.clone(),
        }
    }
}

impl DaemonSessionHost {
    /// The sessions this daemon holds a live agent for, for a listing outside this crate to read
    /// (`tddy_session_activity::session_reader::list_sessions_in_dir`).
    pub async fn live_sessions(&self) -> tddy_daemon_kernel::live_sessions::LiveSessions {
        self.terminal_sessions().live_sessions().await
    }
}
