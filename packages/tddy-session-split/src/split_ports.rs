//! What the split topic needs from the session host that is not one of its fields, and the owned
//! handle that carries both.
//!
//! A split session is an agent paired with a codebase on a sandboxed checkout: its session room,
//! its context read from the codebase host, its teardown. Those read a fixed set of host fields
//! (held by [`SplitSessions`]) and reach four capabilities that are not fields and live in wiring
//! above this topic: [`SplitHost`] is how the topic reaches them without naming the host. It
//! extends [`AgentHostCallbacks`], so the agent topic's callbacks (`worktree_snapshot` among them)
//! come through the same handle.
//!
//! Its fields carry the host's names, so a method that moves from `impl DaemonSessionHost` to
//! `impl SplitSessions` changes its `impl` header and nothing in the body. This follows
//! [`AgentRoster`](super::agent_host_callbacks::AgentRoster) exactly.

use std::sync::Arc;
use tddy_git_exec_contract::GitResolver;

use tddy_daemon_extensions::{
    ReachableSessions, RemoteSnapshotSource, SplitRoomHosting, WorktreeSnapshot,
};
use tddy_daemon_kernel_api::api::{AgentToolSocketBinder, UserDirs};
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_daemon_sandbox_api::api::WorkspaceJails;
use tddy_host_service::peer_routing::PeerRouting;
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::session::{
    DeleteSessionRequest, DeleteSessionResponse, StartSessionRequest, StartSessionResponse,
};
use tddy_service_interface::proto::session_agents_svc::SessionAgentService;
use tddy_service_interface::proto::session_agents_svc::{
    AgentConversationChunk, SessionAgentRoster,
};
use tddy_service_interface::proto::session_files::{
    ContextFileBatchChunk, ContextFileChunk, ContextManifestEntry, HostDocumentChunk,
    SessionFilesService,
};
use tddy_session_activity_api::api::codebase_host_reports::CodebaseHostWatch;
use tddy_session_activity_api::api::session_records::SessionRecords;
use tddy_session_activity_rules::codebase_connection::CodebaseHostSubscription;
use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;
use tddy_session_files_api::api::context_sync::ContextDirs;
use tddy_session_files_api::api::launch_session_files::LaunchSessionFiles;
use tddy_worktree_service_api::api::host_worktrees::HostWorktrees;
use tddy_worktree_service_api::api::stream::MpscResultStream;

use tddy_cli_sessions::cli_session_manager::CliSessionManager;
use tddy_session_agents::agent_host_callbacks::{AgentHostCallbacks, AgentRoster};

/// This daemon's `session_files.SessionFilesService` surface, as the split topic reads context
/// through it: routed, so a read naming another daemon is served by that daemon.
pub type SplitSessionFiles = dyn SessionFilesService<
    StreamContextManifestStream = MpscResultStream<ContextManifestEntry>,
    StreamReadContextFileStream = MpscResultStream<ContextFileChunk>,
    StreamReadContextFileBatchStream = MpscResultStream<ContextFileBatchChunk>,
    StreamReadHostDocumentStream = MpscResultStream<HostDocumentChunk>,
>;

/// This daemon's `session_agents.SessionAgentService` surface, as the split topic reads a roster
/// through it.
pub type SplitSessionAgents = dyn SessionAgentService<
    StreamSessionAgentsStream = MpscResultStream<SessionAgentRoster>,
    PromptAgentConversationStream = MpscResultStream<AgentConversationChunk>,
    ResumeAgentConversationStream = MpscResultStream<AgentConversationChunk>,
>;

/// The capabilities of the session host the split topic calls and does not own.
///
/// Implemented once, on the host, in wiring (`svc_agent_host_ports`).
#[async_trait::async_trait]
pub trait SplitHost: AgentHostCallbacks {
    /// Start the `workspace` session that holds a sandboxed codebase's checkout: the host's own
    /// session start, reached from here because the launch topic sits above this one.
    async fn start_workspace_session(
        &self,
        req: StartSessionRequest,
        progress: &AttachmentProgressSink,
    ) -> Result<Response<StartSessionResponse>, Status>;

    /// Delete a session through the handler an operator's `DeleteSession` reaches, which is what
    /// stops its jail and removes its worktree.
    async fn delete_session(
        &self,
        request: Request<DeleteSessionRequest>,
    ) -> Result<Response<DeleteSessionResponse>, Status>;

    /// This daemon's session-file surface, which a context read is served at whichever host holds
    /// the codebase.
    fn session_files(&self) -> Arc<SplitSessionFiles>;

    /// This daemon's roster surface, which a split agent's withdrawals are read back through.
    fn session_agents(&self) -> Arc<SplitSessionAgents>;
}

/// Where a split agent's session pointer is placed and removed: #829's pointer placement
/// (`tddy-agent-launch`), reached through this port because that crate sits above this one.
pub trait SplitSessionPointers: Send + Sync {
    /// Place `pointer` in `session_dir` on this host — `<session_dir>/session.json` owner-only
    /// with its `bin/tddy-tools` wrapper exec'ing `real_tddy_tools` (`#session-isolation` 4/5),
    /// never in a repository — and return `on_exit` preceded by the pointer's removal, for the
    /// agent's spawn to run once the agent has exited.
    fn place(
        &self,
        pointer: &tddy_core::session_pointer::SessionPointer,
        session_dir: &std::path::Path,
        real_tddy_tools: &std::path::Path,
        on_exit: Option<tddy_cli_sessions::cli_session_manager::ExitHook>,
    ) -> Result<Option<tddy_cli_sessions::cli_session_manager::ExitHook>, Status>;

    /// Remove the pointer [`Self::place`] put in `session_dir`: for a spawn that failed after the
    /// pointer was placed, when no agent exists whose exit would remove it.
    fn remove(&self, session_dir: &std::path::Path);
}

/// How a split agent's binary is found: the host's coding agents resolve the named agent.
pub type AgentBinary = Arc<dyn Fn(&str) -> Result<String, Status> + Send + Sync>;

/// The session host's split fields, owned, plus its callbacks.
///
/// Built per call by the host (`DaemonSessionHost::split_sessions`). Every shared field is the
/// `Arc` the host holds, so a clone of this talks to the registries, rooms and peers the host does.
#[derive(Clone)]
pub struct SplitSessions {
    /// The git a split session's worktrees are made and removed with.
    pub git: GitResolver,
    /// What removes a session's worktree, on this host or through its user's shell, injected by
    /// the composition root. A delete of a session with a worktree is refused on a host with none.
    pub worktrees: Option<Arc<dyn HostWorktrees>>,
    /// The filesystem a split session reads and writes through: the host's.
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
    /// What fills a split session's context directory, over the host's filesystem and context
    /// tree. Injected by the composition root.
    pub context_dirs: Arc<dyn ContextDirs>,
    /// The session files a split start materializes attachments through and names them with.
    pub session_files: Arc<dyn LaunchSessionFiles>,
    /// This host's project registry.
    pub projects: Arc<dyn tddy_projects_api::api::ProjectStore>,
    pub config: DaemonConfig,
    /// Where this deployment's tddy binaries are, resolved by the composition root: what a split
    /// or jailed-codebase agent's `tddy-tools` is found in.
    pub toolchain: tddy_daemon_kernel_config::toolchain::TddyToolchain,
    pub tddy_data_dir: std::path::PathBuf,
    /// Where a user's sessions and projects live, resolved by the composition root.
    pub user_dirs: Arc<dyn UserDirs>,
    pub peer_routing: PeerRouting,
    /// How a split session's room is hosted over a checkout on another daemon, and the join its
    /// agent is spawned with. A host with no room integration refuses split placement here.
    pub split_rooms: Arc<dyn SplitRoomHosting>,
    /// The host as a split session's room reaches it: the services that room serves.
    pub reachable_sessions: Arc<dyn ReachableSessions>,
    /// The workspace jails this host holds, and what builds one.
    pub workspace_jails: Arc<dyn WorkspaceJails>,
    pub cli_manager: Arc<CliSessionManager>,
    /// The binary a split agent is spawned with: its coding agent as it resolves on this
    /// host, refused when it is found nowhere (`#agent-tools 19/19`).
    pub agent_binary: AgentBinary,
    pub session_tokens: Option<tddy_daemon_auth_session_tokens::SessionTokens>,
    /// The host's coding-agent registry, operator overrides included: the split agent's spec is
    /// read from it ([`crate::agent_argv::split_agent_spec`]), never from the embedded one.
    pub coding_agents: Arc<tddy_coding_agent_specs::CodingAgentRegistry>,
    /// Where the split agent's session pointer is placed, and removed when it exits.
    pub session_pointers: Arc<dyn SplitSessionPointers>,
    /// The agent topic's handle: the split start resolves the request's agent defs through it.
    pub agent_roster: AgentRoster,
    /// The agent-tool socket of each session's OS user (`#agent-tools` 26/28): what a split or
    /// jailed-codebase agent is told to report and call tools over.
    pub agent_tool_sockets: Arc<dyn AgentToolSocketBinder>,
    /// The watcher of every split session's codebase host, which this start/resume subscribes the
    /// session to and its teardown unsubscribes; `None` on a host with none, which announces
    /// nothing about codebase connections.
    pub codebase_connections: Option<Arc<dyn CodebaseHostWatch>>,
    /// The host's session records: the label a session is shown as, and the answer wait a split
    /// start records.
    pub session_records: Arc<dyn SessionRecords>,
    /// The host's capabilities that are not fields.
    pub host: Arc<dyn SplitHost>,
}

impl SplitSessions {
    /// Subscribe this live split session to its codebase host, so its connection changes become
    /// its own activity. A host with no watcher announces nothing. A session that stops is dropped
    /// by the liveness the watcher prunes with — the host's own "which sessions are live" — so a
    /// stop needs no call here.
    pub(crate) fn watch_codebase_host(&self, subscription: CodebaseHostSubscription) {
        hand_to_watch(self.codebase_connections.as_deref(), subscription);
    }

    /// The display label the drawer shows `session_id` as, read the same way.
    pub(crate) fn session_label(&self, os_user: &str, session_id: &str) -> String {
        let sessions_base = self
            .user_dirs
            .sessions_base_for_user(os_user, Some(&self.tddy_data_dir))
            .unwrap_or_else(|| self.tddy_data_dir.clone());
        self.session_records.label_for(&sessions_base, session_id)
    }
}

impl SplitSessions {
    /// The signer and verifier an agent's own credential is minted with, or the refusal a daemon
    /// that signs nothing gives.
    pub(crate) fn session_tokens(
        &self,
    ) -> Result<&tddy_daemon_auth_session_tokens::SessionTokens, Status> {
        self.session_tokens.as_ref().ok_or_else(|| {
            Status::failed_precondition(
                "this daemon signs no session tokens, so an agent's tool calls could not be \
                 authenticated: configure `github:` — which gives the daemon its signing \
                 identity — and retry",
            )
        })
    }

    /// The daemon's [`tddy_daemon_auth_session_tokens::SessionTokens`] when this host signs tokens,
    /// or `None` on a host that signs nothing.
    pub fn session_tokens_cloned(&self) -> Option<tddy_daemon_auth_session_tokens::SessionTokens> {
        self.session_tokens.clone()
    }

    /// The host as the source a room's poll loop measures a peer's checkout with: one
    /// `worktree_snapshot` callback per poll.
    pub(crate) fn remote_worktree_snapshots(&self) -> Arc<dyn RemoteSnapshotSource> {
        Arc::new(HostWorktreeSnapshots {
            host: Arc::clone(&self.host),
        })
    }
}

/// [`AgentHostCallbacks::worktree_snapshot`] as a [`RemoteSnapshotSource`].
struct HostWorktreeSnapshots {
    host: Arc<dyn SplitHost>,
}

#[async_trait::async_trait]
impl RemoteSnapshotSource for HostWorktreeSnapshots {
    async fn snapshot(
        &self,
        session_token: &str,
        codebase_session_id: &str,
        codebase_instance_id: &str,
    ) -> Result<WorktreeSnapshot, Status> {
        self.host
            .worktree_snapshot(session_token, codebase_session_id, codebase_instance_id)
            .await
    }
}

/// Give `subscription` to the host's codebase watch. A host with none says which session and
/// which codebase host will go unannounced.
fn hand_to_watch(watch: Option<&dyn CodebaseHostWatch>, subscription: CodebaseHostSubscription) {
    match watch {
        Some(watch) => watch.subscribe(subscription),
        None => log::warn!(
            "this host has no codebase-connection watcher: session {} will not be told when codebase host {} connects or disconnects",
            subscription.session_id,
            subscription.codebase_host
        ),
    }
}

/// Who bears a session token, as this daemon's keys prove it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenBearer {
    /// A person's own token.
    Person,
    /// A token minted for a session's agent, naming the session it was minted for — `None` for an
    /// agent token minted before tokens named their session, which proves no session.
    Agent { session_id: Option<String> },
}

#[cfg(test)]
mod codebase_watch_tests {
    use super::hand_to_watch;
    use std::sync::Mutex;
    use tddy_session_activity_api::api::codebase_host_reports::CodebaseHostWatch;
    use tddy_session_activity_rules::codebase_connection::CodebaseHostSubscription;

    /// The subscriptions a watch was given, kept in memory.
    #[derive(Default)]
    struct KeptSubscriptions(Mutex<Vec<CodebaseHostSubscription>>);

    impl CodebaseHostWatch for KeptSubscriptions {
        fn subscribe(&self, subscription: CodebaseHostSubscription) {
            self.0
                .lock()
                .expect("the kept subscriptions are not poisoned")
                .push(subscription);
        }
    }

    #[test]
    fn a_split_sessions_codebase_subscription_is_handed_to_the_hosts_watch() {
        // Given a host with a codebase watch
        let watch = KeptSubscriptions::default();
        let subscription = CodebaseHostSubscription {
            session_id: "s1".to_string(),
            os_user: "ada".to_string(),
            project_id: "p1".to_string(),
            label: "fix-login".to_string(),
            codebase_host: "workstation-b".to_string(),
        };

        // When a split session is subscribed to its codebase host
        hand_to_watch(Some(&watch), subscription.clone());

        // Then the watch holds exactly that subscription
        assert_eq!(
            watch.0.into_inner().expect("not poisoned"),
            vec![subscription]
        );
    }
}
