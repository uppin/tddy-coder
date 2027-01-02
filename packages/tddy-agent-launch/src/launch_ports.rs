//! What the launch topic needs from the session host that is not one of its fields, and the owned
//! handle that carries both.
//!
//! The launch topic starts agent sessions: the stack-parent, stack-child and conversation spawns,
//! the sandboxed Claude and Cursor jails, their relaunch and resume, and the Claude CLI start. Those
//! read a fixed set of host fields (held by [`LaunchSessions`]) and reach two capabilities that are
//! not fields and live in wiring above this topic: [`LaunchHost`] is how the topic reaches them
//! without naming the host.
//!
//! [`LaunchSessions`] carries the fields the topic's bodies read, plus the roster handle, the split
//! handle, the presenter-observer deps and the two fields attachment materialization reads. Its
//! fields carry the host's names, so a method
//! that moves from `impl DaemonSessionHost` to `impl LaunchSessions` changes its `impl` header and
//! nothing in the body, and the `self.clone()` it hands to a task is textually the same. This
//! follows [`AgentRoster`](tddy_session_agents::agent_host_callbacks::AgentRoster) and
//! [`SplitSessions`](tddy_session_split::split_ports::SplitSessions) exactly.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use tddy_git_exec_contract::{GitProgram, GitResolver};

use tddy_accounts_api::api::VaultPassphraseAsker;
use tddy_daemon_extensions::{ReachableSessions, RoomAdmission, SessionReach, SessionRooms};
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_daemon_kernel::relay_idle::RpcActivity;
use tddy_daemon_kernel::SessionUserResolver;
use tddy_git_api::api::HostGit;
use tddy_host_service_api::api::peer_routing::PeerRouting;
use tddy_rpc::Status;
use tddy_service_interface::proto::session::SessionAttachment;
use tddy_session_agents::session_agent_clone::HostedAgentClones;
use tddy_session_agents::session_agent_inference::SessionAgentInferenceStore;
use tddy_spawn::spawn_worker::SpawnClient;
use tddy_spawn::supervisor_client::SpawnBackendChoice;
use tddy_ssh_key_api::api::{KeySettler, OperatorPassphrase};
use tddy_subagent_worktree_api::api::conversation_call::ConversationCalls;
use tddy_subagent_worktree_api::api::conversation_worktrees::ConversationWorktreeSource;
use tddy_task_api::api::Tasks;
use tddy_tool_engine_api::api::session_tools::SessionTools;
use tddy_tool_engine_api::api::start_ledger::SessionStartLedger;
use tddy_workflow_recipes_api::api::recipe_resolver::WorkflowRecipes;
use tddy_worktree_service_api::api::host_worktrees::HostWorktrees;
use tddy_worktree_service_rules::removal::no_worktree_operations;

use crate::host_session_socket::HostSessionSockets;
use tddy_cli_sessions::cli_session_manager::CliSessionManager;
use tddy_daemon_kernel::session_notification::SessionNotification;
use tddy_session_activity_api::api::notification_publisher::NotificationPublisher;
use tddy_session_activity_api::api::presenter_observers::PresenterObservers;
use tddy_session_activity_api::api::session_records::SessionRecords;
use tddy_session_agents::agent_host_callbacks::AgentRoster;
use tddy_session_files_api::api::attachment_progress::AttachmentMaterialization;
use tddy_session_files_api::api::launch_session_files::LaunchSessionFiles;
use tddy_session_split::split_ports::SplitSessions;
use tddy_work_queue_api::api::rpc::WorkQueueHandler;

use crate::session_acting_identity::SessionAccountAccess;
use crate::session_acting_identity::SessionIdentity;

/// The capabilities of the session host the launch topic calls and does not own.
///
/// Implemented once, on the host, in wiring (`svc_agent_host_ports`).
pub trait LaunchHost: Send + Sync {
    /// The host-side dispatch a jail built for `session_id` relays family B to, bound to that
    /// session (the host's `sandbox_rpc_handler`).
    fn sandbox_rpc_handler(
        &self,
        session_id: &str,
        session_dir: &Path,
    ) -> Arc<dyn tddy_sandbox_runner_api::api::HostRpcHandler>;

    /// This daemon's PR-stack handler, which a stack base or a stack link owned by a peer is asked
    /// of, or `FAILED_PRECONDITION` when the host was never given the RPC families.
    fn work_queue(&self) -> Result<Arc<dyn WorkQueueHandler>, Status>;

    /// What a session's vault reads go through: this daemon's vaults, how a session token names
    /// its owner, and the token the session was started with.
    fn session_account_access(&self, session_token: &str) -> SessionAccountAccess;

    /// What reads the vault of `subject` — the GitHub user a session token resolved to — for a
    /// start the daemon makes on that person's behalf with no token in hand (a jailed shell tab's
    /// provider route).
    fn subject_account_access(&self, subject: &str) -> SessionAccountAccess;

    /// The identity a session of `project_id` is launched with — its commit pairs and the handler
    /// that answers its tools' `github-token` — over the project's assignments as they stand now.
    /// Neither when the project cannot be read (logged by the host).
    fn session_identity(
        &self,
        os_user: &str,
        session_id: &str,
        project_id: &str,
        session_token: &str,
    ) -> SessionIdentity;

    /// Where a session's PR is read: the host's GitHub inbox. A listing peeks its cache through
    /// this and never waits on GitHub (`#workqueue` 4/14).
    fn pull_requests(
        &self,
    ) -> Arc<dyn tddy_worktree_service_api::api::session_pull_requests::SessionPullRequests>;

    /// An orchestrator-role session of `project_id` is running — just started, or just resumed
    /// — so the host watches the project's remote trunk for it until it stops (`#orchestra` 5/9).
    /// `session_token` is the caller's, from which the project's GitHub account is read.
    fn orchestrator_running(
        &self,
        os_user: &str,
        project_id: &str,
        session_id: &str,
        session_token: &str,
    );
}

/// Who a start asks for a passphrase: one endpoint, by its two ports.
#[derive(Clone)]
pub struct OperatorAskers {
    /// Asks for an SSH key's passphrase.
    pub key: Arc<dyn OperatorPassphrase>,
    /// Asks for a credential vault's passphrase.
    pub vault: Arc<dyn VaultPassphraseAsker>,
}

impl OperatorAskers {
    /// Both ports of `endpoint`.
    pub fn of(endpoint: Arc<impl OperatorPassphrase + VaultPassphraseAsker + 'static>) -> Self {
        Self {
            key: endpoint.clone(),
            vault: endpoint,
        }
    }
}

/// The session host's launch fields, owned, plus its callbacks.
///
/// Built per call by the host (`DaemonSessionHost::launch_sessions`). Every shared field is the
/// `Arc` the host holds, so a clone of this talks to the managers, registries and jails the host
/// does.
#[derive(Clone)]
pub struct LaunchSessions {
    /// The git a launch cuts, inspects and removes worktrees with, resolved when first needed.
    pub git: GitResolver,
    pub config: DaemonConfig,
    pub tddy_data_dir: PathBuf,
    pub staging_base_dir: PathBuf,
    pub peer_routing: PeerRouting,
    pub cli_manager: Arc<CliSessionManager>,
    /// Sandboxed claude-cli sessions (darwin Seatbelt).
    pub sandbox_manager: Arc<tddy_daemon_sandbox::sandbox_session::SandboxSessionManager>,
    pub task_registry: Arc<dyn Tasks>,
    /// The per-OS-user host-session sockets and the tool sessions they answer.
    pub host_session_sockets: Arc<HostSessionSockets>,
    /// The agent-tool socket of each session's OS user (`#agent-tools` 26/28): what a session's
    /// hooks, `tddy-tools notify` and tool calls are pointed at.
    pub agent_tool_sockets: Arc<tddy_daemon_kernel::agent_tool_sockets::AgentToolSockets>,
    pub agent_activity_hub: Arc<tddy_daemon_kernel::AgentActivityHub>,
    /// The agent topic's handle: a jail start claims its seeded clones and resolves its agent defs
    /// through it.
    pub agent_roster: AgentRoster,
    /// The split topic's handle: a start or resume of a split or jailed-codebase session, and a
    /// delete of its paired checkout, go through it.
    pub split_sessions: SplitSessions,
    /// Who follows the presenter of a freshly spawned workflow session.
    pub presenter_observers: Arc<dyn PresenterObservers>,
    pub user_resolver: SessionUserResolver,
    pub spawn_client: Option<Arc<SpawnClient>>,
    /// Which privileged backend spawns and clones on this host, chosen once at startup. Read beside
    /// `spawn_client`, never re-derived from config.
    pub spawn_backend: SpawnBackendChoice,
    /// Where a clone's `SSH_ASKPASS` helper asks for a key passphrase. `None` on a host without a
    /// daemon runtime, whose SSH clones are then given no helper.
    pub askpass: Option<OperatorAskers>,
    /// What makes the SSH key a clone, a target or a session's agent needs usable.
    pub key_settler: Arc<dyn KeySettler>,
    /// The daemon's open credential vaults. `None` on a host that keeps none, whose starts read
    /// no vault and settle nothing (`#vault-prompt` 3/5).
    pub vaults: Option<Arc<dyn tddy_credentials_api::api::CredentialVaults>>,
    /// What asks a locked vault's owner for its passphrase before a start reads it. `None` on a
    /// host with none wired, whose starts settle nothing and read fail per-read, as before.
    pub vault_gate: Option<Arc<dyn tddy_accounts_api::api::VaultGate>>,
    /// What a resume settles its owner's locked vault with before resolving the session's
    /// account (`#vault-prompt` 5/5): the installed settle, over the gate above. `None`
    /// on a host with none installed, whose resumes read the vault as it stands, as before.
    pub session_vault_settle: Option<crate::session_vault_settle::SessionVaultSettle>,
    pub workspace_sandboxes:
        Arc<tddy_daemon_sandbox::workspace_tool_sandbox::WorkspaceSandboxRegistry>,
    /// The relay's idle tracker, bumped on every RPC this topic serves.
    pub rpc_activity: RpcActivity,
    /// What each agent session's own conversation says its agent is doing, which `ListSessions`
    /// reports.
    pub session_agent_inference: Arc<SessionAgentInferenceStore>,
    pub session_rooms: Arc<dyn SessionRooms>,
    /// The checkouts this daemon holds on other daemons' behalf; a delete forgets the one it holds
    /// for the session.
    pub hosted_agent_clones: Arc<HostedAgentClones>,
    pub session_admissions: Arc<dyn RoomAdmission>,
    /// The coding agents declared as tools (`#agent-tools 2/12`). Every launch has them
    /// (`#agent-tools 19/19`): a host that installed none is given an empty registry, whose every
    /// agent session is refused for naming no spec — nothing is launched by hand.
    pub coding_agents: Arc<crate::spec_launch::HostCodingAgents>,
    /// The host's session records: the listing, the row enrichment, deletion, the session's label
    /// and the answer wait a launch records.
    pub session_records: Arc<dyn SessionRecords>,
    /// Where a start's harness profiles resolve from — the `<tddyhome>/agents` directory read
    /// through the discovery port, which the composition root wires. [`NoHarnessProfiles`]
    /// (no profiles) until it does.
    pub harness_profiles: Arc<dyn tddy_discovery_api::api::harness_profile::HarnessProfileSource>,
    /// The start-time warm-up gate a sandboxed cli-harness start runs its seeded agents through.
    /// [`NoAgentWarmup`](tddy_discovery_api::api::warmup::NoAgentWarmup) (nothing warms) until the
    /// composition root wires the probes.
    pub agent_warmup: Arc<dyn tddy_discovery_api::api::warmup::AgentWarmup>,
    /// What indexes a session's worktree for a start that asked for a semantic index. The host's
    /// unwired value refuses such a start.
    pub semantic_indexer: Arc<dyn tddy_semantic_index_api::api::SemanticIndexer>,
    /// The host's capabilities that are not fields.
    pub host: Arc<dyn LaunchHost>,
    /// The session's files as a launch needs them: attachment materialization, the context-doc
    /// listing and the context allow-list.
    pub session_files: Arc<dyn LaunchSessionFiles>,
    /// What extends a session's reach beyond this host when it is connected to.
    /// [`NoSessionReach`](tddy_daemon_extensions::NoSessionReach) when nothing is wired.
    pub session_reach: Arc<dyn SessionReach>,
    /// The host as an extension reaches back into it when it is told of a reach.
    pub reachable_sessions: Arc<dyn ReachableSessions>,
    /// The hook-log followers of this daemon's target sessions, by session id.
    pub remote_hook_followers: crate::remote_hook_follower::RemoteHookFollowers,
    /// Where a target session's followed hooks are delivered: this daemon's activity handling.
    /// `None` on a host that serves none, whose target sessions then start no follower.
    pub hook_report_delivery: Option<Arc<dyn crate::remote_hook_delivery::HookReportDelivery>>,
    /// Reads a Coder account's credentials from its owner's vault, for a session whose target
    /// is a Coder workspace (`coder_target::shell_for_coder_target`).
    pub coder_credentials:
        Arc<dyn tddy_host_service_api::api::coder_workspaces::CoderCredentialSource>,
    /// The launch scripts cached in the tddy home, which a CLI agent's launch on a target reads.
    /// `None` on a host the composition root gave none, which refuses such a launch.
    pub launch_scripts:
        Option<Arc<dyn tddy_host_roster_api::api::launch_scripts::CachedLaunchScripts>>,
    /// The jails of the host's jailed shell tabs (`#session-liveness` 5/8): a restored
    /// `sandbox` → `shell` tab is registered here, and a delete stops its session's.
    pub tab_jails: Arc<tddy_daemon_sandbox::tab_jails::TabJails>,
    /// What starts a tab's jail in place of this topic's own jail launch
    /// ([`crate::tab_jail_launch`]); `None` on every host but one a test gave a double.
    pub tab_jail_spawn: Option<Arc<dyn tddy_daemon_sandbox::tab_jails::TabJailSpawn>>,
    /// What resolves a target session's target for its tabs in place of this topic's own
    /// ([`crate::tab_target_shell`], `#session-liveness` 6/8); `None` on every host but one a test
    /// gave a double.
    pub tab_target_shell: Option<Arc<dyn crate::tab_target_shell::TabTargetShell>>,
    /// Which shell a restored shell or jailed tab runs; `None` on a host with no lookup installed,
    /// whose restores drop those tabs.
    pub login_shells: Option<Arc<dyn tddy_terminal_rpc_api::api::LoginShells>>,
    /// What clones a project during `STEP_CLONE` in place of [`crate::clone_backend::CloneBackend`];
    /// `None` in production.
    pub project_cloner: Option<Arc<dyn crate::project_cloner::ProjectCloner>>,
    /// What cuts a local session worktree in place of `create_session_worktree`; `None` in production.
    pub worktree_cut: Option<Arc<dyn tddy_session_split::worktree_cut::WorktreeCut>>,
    /// What keeps a jail's conversations in worktrees of their own, installed by the composition
    /// root. `None` refuses a jail launch.
    pub conversation_worktrees: Option<Arc<dyn ConversationWorktreeSource>>,
    /// What runs project-home session git ops in place of `run_git_op`; `None` in production.
    pub session_git_op_runner:
        Option<Arc<dyn tddy_worktree_service_api::api::session_git_ops::SessionGitOpRunner>>,
    /// What starts git and drives a target on behalf of a session's worktree, installed by the
    /// composition root. `None` refuses, by name, the work that needs it.
    pub worktrees: Option<Arc<dyn HostWorktrees>>,
    /// The git sessions' worktrees are cut, read and pushed with, installed by the composition
    /// root. `None` refuses the work that needs it.
    pub host_git: Option<Arc<dyn HostGit>>,
    /// The workflow recipes a managed session is driven by, installed by the composition root.
    /// `None` refuses, by name, a start or resume that names a recipe.
    pub workflow_recipes: Option<Arc<dyn WorkflowRecipes>>,
    /// The clock session-start deadlines and cancel grace are measured on; `RuntimeStartClock` in
    /// production.
    pub start_clock: Arc<dyn crate::start_deadline::StartClock>,
    /// What ends a session's tabs beside its main, and the conversations open on it, when the
    /// session is deleted (docs/ft/daemon/session-liveness.md § Closing a session).
    pub session_tabs: Arc<dyn SessionTabEnding>,
    /// The closes running on this host: a resume or a delete of a session being closed is refused.
    pub session_closes: Arc<dyn SessionClosesInFlight>,
    /// The daemon's Prometheus metrics, copied from the host each call's `LaunchSessions` is
    /// built from. `None` on a host the composition root installed none on — and on every test
    /// host, which asserts outcomes, not counters.
    pub metrics: Option<Arc<dyn crate::metrics_api::MetricsRecorder>>,
    /// What captures an agent that outlives its stop grace, before it is killed.
    pub capturer: Arc<dyn crate::process_capture_api::AgentCapturer>,
    /// The filesystem launches read and write through — `DiskFs` in production, `MemFs` in a
    /// test that drives a launch without touching disk.
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
    /// The sandbox's host effects: the materialiser, probe and context-dir builder every jail
    /// launch is built and spawned with. Injected by the composition root.
    pub sandbox_ports: tddy_sandbox_api::api::SandboxPorts,
    /// The one `WatchSessions` feed per OS user, shared by every watcher and built from this
    /// handle's fields on first use.
    pub session_list_feeds: Arc<crate::session_list_feed_ports::SessionListFeeds>,
    /// The bus a termination's capture is published on (`#hard-stop` 2/5). `None` on a host
    /// with none installed — and on every test host but one that records what a publish
    /// reached — whose stops capture without announcing.
    pub session_notification_bus: Option<Arc<dyn NotificationPublisher<SessionNotification>>>,
    /// The sessions' exec tool ports, installed by the composition root: which tools a project's
    /// main may call, and the ledger of the starts a session asks for. `None` refuses, by name, a
    /// main's launch and a recorded start.
    pub session_tools: Option<SessionTools>,
}

/// The closes running on this host (docs/ft/daemon/session-liveness.md § Closing a session), as the
/// work a close must not race asks them: a resume would start an agent in a worktree the close is
/// about to remove, and a delete would take the directory the close records its outcome in.
pub trait SessionClosesInFlight: Send + Sync {
    /// Refused `ALREADY_EXISTS`, naming the close, while a close of `session_id` runs. Not
    /// `FAILED_PRECONDITION`: a peer forwarding a delete reads that as "no such session".
    fn refuse_while_closing(&self, session_id: &str) -> Result<(), Status>;
}

/// Ends every tab of a session other than its main — each tab of its roster and each live
/// terminal, the tmux sessions their chains record here or on the session's target, jailed tabs —
/// and every subagent conversation open on it, here or on the daemon that runs it.
///
/// The terminal roster and the conversation table live in wiring above this topic, so a delete
/// reaches them through this port (implemented once, on the host). A close ends the same tabs
/// through the same code, one step each.
#[async_trait::async_trait]
pub trait SessionTabEnding: Send + Sync {
    /// End them for session `session_id`, a target reached — and a conversation on another daemon
    /// cancelled — with `session_token`'s account. Every tab and conversation is attempted; the
    /// error names each one that could not be ended. A session with no directory on this daemon
    /// has nothing to end.
    async fn end_tabs_and_conversations(
        &self,
        session_id: &str,
        session_token: &str,
    ) -> Result<(), Status>;
}

impl LaunchSessions {
    /// Settle the vault of the owner `session_token` names before resuming `session_id`
    /// (`#vault-prompt` 5/5): a locked vault is asked for once, up front, so every account the
    /// resume resolves finds it open. No owner, or no installed settle, reads the vault as it
    /// stands, as before.
    pub(crate) async fn settle_vault_before_resume(
        &self,
        session_token: &str,
        session_id: &str,
    ) -> Result<(), Status> {
        let (Some(settle), Some(owner)) = (
            self.session_vault_settle.as_ref(),
            (self.user_resolver)(session_token),
        ) else {
            return Ok(());
        };
        settle.before_resume(&owner, session_id).await
    }

    /// The worktree operations this host was given, or the refusal naming `what` was not done.
    pub(crate) fn host_worktrees(&self, what: &str) -> Result<Arc<dyn HostWorktrees>, Status> {
        self.worktrees
            .clone()
            .ok_or_else(|| no_worktree_operations(what))
    }

    /// The exec tool ports this host was given, or the refusal naming `what` was not done.
    pub(crate) fn session_tools_to(&self, what: &str) -> Result<&SessionTools, Status> {
        self.session_tools.as_ref().ok_or_else(|| {
            Status::failed_precondition(format!(
                "this host has no exec tools installed, so it cannot {what}"
            ))
        })
    }

    /// The ledger of the starts the session kept in `session_dir` asked for.
    pub fn start_ledger_in(
        &self,
        session_dir: &Path,
    ) -> anyhow::Result<Arc<dyn SessionStartLedger>> {
        self.session_tools_to("record a start")
            .map_err(|status| anyhow::anyhow!(status.message().to_string()))?
            .starts
            .recovered_in_session_dir(session_dir, self.fs.clone())
    }

    /// The git operations this host was given, or the refusal that it was given none.
    pub(crate) fn host_git(&self) -> Result<Arc<dyn HostGit>, Status> {
        self.host_git
            .clone()
            .ok_or_else(tddy_session_split::service_util::no_git_operations)
    }

    /// The workflow recipes this host was given, or the refusal that it was given none.
    pub(crate) fn workflow_recipes(&self) -> Result<Arc<dyn WorkflowRecipes>, Status> {
        self.workflow_recipes.clone().ok_or_else(|| {
            Status::failed_precondition("this session host was given no workflow recipes")
        })
    }

    /// The git this host runs, or why it cannot be resolved.
    pub(crate) fn git_program(&self) -> Result<GitProgram, Status> {
        (self.git)().map_err(|e| Status::internal(e.to_string()))
    }

    /// The conversation rule a jail's relayed calls run under, over this host's git and
    /// filesystem. A host with no conversation worktree source installed is refused.
    pub(crate) fn conversation_calls(&self) -> Result<Arc<dyn ConversationCalls>, Status> {
        let source = self.conversation_worktrees.as_ref().ok_or_else(|| {
            Status::failed_precondition(
                "this host has no conversation worktree source installed, so a jail's \
                 conversations cannot be served",
            )
        })?;
        Ok(source.calls(self.git_program()?, self.fs.clone()))
    }

    /// The configured agent-key lifetime (`ssh_keys.agent_lifetime_seconds`, eight hours unset —
    /// `#key-unlock` 1/7), what a key the loader loads stays in an agent.
    fn configured_key_lifetime(&self) -> tddy_ssh_key_api::api::KeyLifetime {
        self.config.ssh_keys.as_ref().map_or_else(
            tddy_ssh_key_api::api::KeyLifetime::default,
            |keys| {
                tddy_ssh_key_api::api::KeyLifetime::from_config_seconds(keys.agent_lifetime_seconds)
            },
        )
    }

    /// How a key is loaded on a target this launch reaches: the target's own site, kept for the
    /// configured lifetime (`ssh_keys.agent_lifetime_seconds`, eight hours unset —
    /// `#key-unlock` 1/7).
    pub(crate) fn the_target_key_loading(&self) -> tddy_ssh_key_api::api::KeyLoading {
        tddy_ssh_key_api::api::KeyLoading {
            lifetime: self.configured_key_lifetime(),
            site: tddy_ssh_key_api::api::KeySite::Target,
        }
    }

    /// How a key is loaded on the daemon host itself, as the session's OS user: this host's own
    /// site, kept for the configured lifetime, asking through the installed askpass helper
    /// ([`crate::clone_ssh_env::resolve_askpass_path`]) — the way a clone's key is settled
    /// (`#key-unlock` 6/7).
    pub(crate) fn the_daemon_host_key_loading(&self) -> tddy_ssh_key_api::api::KeyLoading {
        tddy_ssh_key_api::api::KeyLoading {
            lifetime: self.configured_key_lifetime(),
            site: tddy_ssh_key_api::api::KeySite::DaemonHost {
                askpass: crate::clone_ssh_env::resolve_askpass_path(),
            },
        }
    }

    /// Start the presenter observer for a freshly spawned workflow session, through the host's
    /// [`PresenterObservers`].
    pub(crate) fn maybe_spawn_presenter_observer(
        &self,
        os_user: &str,
        session_id: &str,
        grpc_port: u16,
    ) {
        self.presenter_observers
            .maybe_spawn_presenter_observer(os_user, session_id, grpc_port);
    }

    /// Pre-creates `session_dir` when needed and materializes the request's attachments before
    /// spawn, through the host's session files.
    pub(crate) async fn prepare_session_attachments(
        &self,
        ctx: &AttachmentMaterialization<'_>,
    ) -> Result<Vec<SessionAttachment>, Status> {
        self.session_files.prepare_session_attachments(ctx).await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;
    use tddy_accounts_api::api::{VaultOperation, VaultPassphraseRequest, VaultPromptAbout};
    use tddy_ssh_key_api::api::{
        AskpassOutcome, KeyOperation, PassphraseRequest, PromptContext, PromptWait,
    };

    use super::*;

    /// An endpoint that records who it was asked for, and answers nothing.
    #[derive(Default)]
    struct RecordingEndpoint {
        asked: Mutex<Vec<String>>,
    }

    #[async_trait]
    impl OperatorPassphrase for RecordingEndpoint {
        async fn ask(&self, request: PassphraseRequest<'_>) -> AskpassOutcome {
            let asked = format!("key of {}", request.operator);
            self.asked.lock().unwrap().push(asked);
            AskpassOutcome::Expired
        }
    }

    #[async_trait]
    impl VaultPassphraseAsker for RecordingEndpoint {
        async fn ask(&self, request: VaultPassphraseRequest<'_>) -> AskpassOutcome {
            let asked = format!("vault of {}", request.operator);
            self.asked.lock().unwrap().push(asked);
            AskpassOutcome::Expired
        }
    }

    #[tokio::test]
    async fn the_askers_of_one_endpoint_ask_it_through_both_ports() {
        // Given the askers of one endpoint
        let endpoint = Arc::new(RecordingEndpoint::default());
        let askers = OperatorAskers::of(Arc::clone(&endpoint));
        let context = PromptContext {
            session_id: None,
            operation: KeyOperation::Clone,
        };

        // When a key's and a vault's passphrase are asked for
        askers
            .key
            .ask(PassphraseRequest {
                operator: "ada",
                subject: "id_ed25519 on build-host",
                wait: PromptWait::AtStart,
                context: &context,
            })
            .await;
        askers
            .vault
            .ask(VaultPassphraseRequest {
                operator: "grace",
                daemon_label: "build-host",
                wait: PromptWait::AtStart,
                about: VaultPromptAbout {
                    session_id: None,
                    operation: VaultOperation::SessionStart,
                },
                attempt: 1,
            })
            .await;

        // Then the one endpoint was asked both
        assert_eq!(
            *endpoint.asked.lock().unwrap(),
            ["key of ada", "vault of grace"]
        );
    }
}
