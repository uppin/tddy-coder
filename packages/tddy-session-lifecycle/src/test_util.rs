//! Shared test helpers for tddy-daemon integration and acceptance tests.
//!
//! Import with:
//! ```ignore
//! use tddy_daemon::test_util::{test_config, test_service, TEST_TOKEN, TEST_USER};
//! ```

mod github_doubles;
mod held_agents;
mod no_cached_launch_scripts;
mod no_context_documents;
mod no_known_recipes;
mod signing;

use std::ops::Deref;
use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::session::{
    CloseSessionPreview, CloseSessionRequest, PreviewCloseSessionRequest,
};
use tddy_service_interface::proto::session::{
    ConnectSessionRequest, ConnectSessionResponse, DeleteSessionRequest, DeleteSessionResponse,
    EnsureProjectHomeSessionRequest, EnsureProjectHomeSessionResponse, GetWorktreeSnapshotRequest,
    GetWorktreeSnapshotResponse, ListSessionsRequest, ListSessionsResponse, RenameSessionRequest,
    RenameSessionResponse, ResumeSessionRequest, ResumeSessionResponse, SessionService,
    SignalSessionRequest, SignalSessionResponse, StartSessionRequest, StartSessionResponse,
};

use crate::cli_session_manager::CliSessionManager;
use crate::config::DaemonConfig;
use crate::connection_service::DaemonSessionHost;
use crate::peer_routing::PeerRouting;
use crate::DaemonRpcFamilies;
use tddy_daemon_kernel::{SessionUserResolver, SessionsBaseResolver};
use tddy_session_lifecycle_contract::HostAssembly;
use tddy_work_queue_api::api::rpc::WorkQueueHandler;

/// Token accepted by [`test_service`] as a valid session token.
pub const TEST_TOKEN: &str = "valid-token";
/// OS user returned for [`TEST_TOKEN`] by [`test_service`].
pub const TEST_USER: &str = "testuser";

/// A warm-up gate that answers every seeded agent ready. The suites above this crate pin the
/// roster and env wiring of a start, not the gate: the gate's own behavior — probes, budgets,
/// the failure a never-ready agent reports — is `tddy-discovery`'s suite
/// (`specialized_agent_warmup_acceptance`). A host that seeded agents must still be wired a
/// gate, because the unwired port refuses a seeded start rather than waving it through.
pub struct AnAnsweringWarmup;

#[async_trait]
impl tddy_discovery_api::api::warmup::AgentWarmup for AnAnsweringWarmup {
    async fn warm_up_agents(
        &self,
        _defs: &[tddy_discovery_api::api::agent_def::SpecializedAgentDef],
        _opts: &tddy_discovery_api::api::warmup::WarmupOptions,
    ) -> Result<(), tddy_discovery_api::api::warmup::AgentWarmupError> {
        Ok(())
    }
}

pub use crate::test_util::github_doubles::{a_github_never_read, NoSignInGitHub};
pub use crate::test_util::no_cached_launch_scripts::NoCachedLaunchScripts;
pub use crate::test_util::no_context_documents::NoContextDocuments;
pub use crate::test_util::no_known_recipes::NoKnownRecipes;

const CONFIG_YAML: &str = "";
const USERS_YAML: &str = "- github_user: \"testuser\"\n  os_user: \"testdev\"\n";

/// Build a minimal [`DaemonConfig`] suitable for unit/acceptance tests.
pub fn test_config(fs: std::sync::Arc<dyn tddy_fs_contract::Fs>) -> DaemonConfig {
    config_from(&fs, CONFIG_YAML)
}

fn config_from(fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>, yaml: &str) -> DaemonConfig {
    config_from_mapping(fs, yaml, USERS_YAML)
}

fn config_from_mapping(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    yaml: &str,
    users_yaml: &str,
) -> DaemonConfig {
    let dir = tempfile::tempdir().expect("create temp dir for test config");
    let path = dir.path().join("config.yaml");
    // The port the fixture's caller handed in: the files are real when it is.
    fs.write(&path, yaml.as_bytes()).expect("write test config");
    fs.write(&dir.path().join("users.yaml"), users_yaml.as_bytes())
        .expect("write test users");
    DaemonConfig::load_on(&**fs, &path).expect("load test config")
}

fn new_connection_service(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: PathBuf,
    assembly: HostAssembly,
) -> Arc<DaemonSessionHost> {
    let service = Arc::new(test_host(fs, sessions_base, assembly));
    service.install_sandbox_rpc_bridge();
    service
}

/// The host [`builtin_coding_agents`] resolves on: no environment variable and an empty `PATH`, its
/// two file questions answered from the given filesystem port.
struct FsOnlyToolHost {
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

impl tddy_actions_contract::ToolHost for FsOnlyToolHost {
    fn env_var(&self, _name: &str) -> Option<String> {
        None
    }

    fn path_dirs(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn is_executable_file(&self, path: &std::path::Path) -> bool {
        self.fs.metadata_follow(path).is_ok_and(|meta| {
            meta.kind == tddy_fs_contract::FsKind::File
                && meta.mode.is_none_or(|mode| mode & 0o111 != 0)
        })
    }

    fn canonicalize(&self, path: &std::path::Path) -> std::io::Result<PathBuf> {
        self.fs.canonicalize(path)
    }
}

/// The coding agents of a fixture host: every built-in spec, with no `<tddyhome>/tools` overrides,
/// resolved the way the daemon resolves them ([`tddy_agent_launch::host_coding_agents`]) — so
/// `tddy-tools` is the build's own (`CARGO_BIN_EXE_tddy-tools`, or the sibling of the test binary in
/// `target/debug`), never whichever one the developer's `PATH` happens to hold. What a suite that
/// never wires its own coding agents gets, so the capability gates have agents to read.
///
/// # Panics
/// When the built-in specs do not load, which no build passes.
#[must_use]
pub fn builtin_coding_agents(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
) -> Arc<tddy_agent_launch::spec_launch::HostCodingAgents> {
    tddy_agent_launch::host_coding_agents::host_coding_agents(
        fs,
        Arc::new(FsOnlyToolHost { fs: Arc::clone(fs) }),
        std::path::Path::new("/nonexistent-tddy-home"),
    )
    .expect("the built-in coding agents load")
}

/// The built-in coding agents on a fixture host that maps each `(agent id, binary)` of `binaries`
/// through that agent's spec — its `binary.env` (`TDDY_CLAUDE_BINARY`, `TDDY_CURSOR_AGENT`,
/// `TDDY_TOOLS_BINARY`, …) answers `binary` on this host alone, never in the process environment.
/// The host's `PATH` is empty, so an agent `binaries` does not name is unavailable rather than
/// found on the machine running the test (`#agent-tools 19/19`) — except `tddy-tools`, which the
/// daemon's host finds beside the daemon binary, here the build's own. What a fixture installs its stub
/// agents with in place of a daemon.yaml `claude_cli.binary_path`.
///
/// `host_of` builds the host from the environment this maps (`(variable, value)` pairs): this
/// production library names no test fixture, so the suite hands the factory in
/// (`tddy_actions_testing::a_tool_host_with_envs_on`).
///
/// # Panics
/// When the built-in specs do not load, or `binaries` names an id that is not a built-in tool or
/// whose spec declares no `binary.env`.
#[must_use]
pub fn coding_agents_with_binaries(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    host_of: impl FnOnce(Vec<(String, String)>) -> Arc<dyn tddy_actions_contract::ToolHost>,
    binaries: &[(&str, &std::path::Path)],
) -> Arc<tddy_agent_launch::spec_launch::HostCodingAgents> {
    coding_agents_with_binaries_over(
        fs,
        host_of,
        std::path::Path::new("/nonexistent-tddy-home/tools"),
        binaries,
    )
}

/// [`coding_agents_with_binaries`] over the operator overrides in `overrides_dir` (a host's
/// `<tddyhome>/tools`): what a fixture whose operator re-configured an agent installs.
///
/// # Panics
/// As [`coding_agents_with_binaries`], and when an override does not load.
#[must_use]
pub fn coding_agents_with_binaries_over(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    host_of: impl FnOnce(Vec<(String, String)>) -> Arc<dyn tddy_actions_contract::ToolHost>,
    overrides_dir: &std::path::Path,
    binaries: &[(&str, &std::path::Path)],
) -> Arc<tddy_agent_launch::spec_launch::HostCodingAgents> {
    let registry = tddy_coding_agent_specs::load_agent_registry(&**fs, overrides_dir)
        .expect("the coding agents and their overrides load");
    let env = binaries
        .iter()
        .map(|(id, binary)| {
            let def = registry
                .get(id)
                .unwrap_or_else(|| panic!("{id} is a built-in tool"));
            let var = def
                .binary
                .env
                .clone()
                .unwrap_or_else(|| panic!("{id}'s spec names its binary's variable"));
            (var, binary.to_string_lossy().into_owned())
        })
        .collect::<Vec<(String, String)>>();
    Arc::new(tddy_agent_launch::spec_launch::HostCodingAgents::new(
        registry,
        tddy_agent_launch::host_coding_agents::daemon_tool_host(host_of(env)),
    ))
}

/// The host [`test_service`] wraps,/// The host [`test_service`] wraps, before it goes behind its `Arc` — for a suite above this crate
/// that must install more on it first (`tddy-daemon-rpc`'s families), and then calls
/// [`DaemonSessionHost::install_sandbox_rpc_bridge`] itself, as [`test_service`] does.
#[must_use]
pub fn test_host(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: PathBuf,
    assembly: HostAssembly,
) -> DaemonSessionHost {
    test_host_with_config(
        std::sync::Arc::clone(&fs),
        sessions_base,
        test_config(std::sync::Arc::clone(&fs)),
        assembly,
    )
}

/// [`test_host`] over `config` instead of [`test_config`] — for a suite that sets what it tests
/// (a short `session_stop.grace_secs`, `#hard-stop` 1/5).
#[must_use]
pub fn test_host_with_config(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: PathBuf,
    config: DaemonConfig,
    assembly: HostAssembly,
) -> DaemonSessionHost {
    let tddy_data_dir = sessions_base.clone();
    let sessions_base_resolver: SessionsBaseResolver =
        Arc::new(move |_| Some(sessions_base.clone()));
    let user_resolver: SessionUserResolver = Arc::new(|token| {
        if token == TEST_TOKEN {
            Some(TEST_USER.to_string())
        } else {
            None
        }
    });
    DaemonSessionHost::new(
        std::sync::Arc::clone(&fs),
        config.clone(),
        sessions_base_resolver,
        tddy_data_dir,
        user_resolver,
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        PeerRouting::local_only(&config),
        Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
        Arc::new(CliSessionManager::new(std::sync::Arc::clone(&fs))),
        builtin_coding_agents(&fs),
        assembly,
    )
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ))
    .with_agent_warmup(std::sync::Arc::new(AnAnsweringWarmup))
    .with_session_files(std::sync::Arc::new(NoContextDocuments))
    .with_launch_scripts(std::sync::Arc::new(NoCachedLaunchScripts))
}

pub use crate::test_util::signing::{
    signing_test_host, signing_test_host_as, SignedTestCredentials, TEST_AGENT_SESSION,
};

/// Daemon under test: the connection service and its session family. The catalogue, exec-tool,
/// project and PR-stack families are served by `tddy-daemon-rpc`, whose own `test_util::TestDaemon`
/// answers them.
#[derive(Clone)]
pub struct TestDaemon {
    inner: Arc<DaemonSessionHost>,
}

pub use crate::test_util::held_agents::{
    conversation_is_open, open_a_remote_conversation, HeldMain, StandInTemperament,
};

impl TestDaemon {
    #[must_use]
    pub fn from_arc(inner: Arc<DaemonSessionHost>) -> Self {
        Self { inner }
    }

    #[must_use]
    pub fn connection(&self) -> &DaemonSessionHost {
        self.inner.as_ref()
    }

    #[must_use]
    pub fn as_arc(&self) -> Arc<DaemonSessionHost> {
        Arc::clone(&self.inner)
    }

    /// Substitute what builds a sandboxed workspace session's jail — same contract as
    /// [`DaemonSessionHost::with_workspace_sandbox_provisioner`], but safe on the shared
    /// `Arc` tests keep inside a [`TestDaemon`].
    pub fn with_workspace_sandbox_provisioner(
        mut self,
        provisioner: Arc<dyn tddy_daemon_sandbox::api::WorkspaceSandboxProvisioner>,
    ) -> Self {
        Arc::make_mut(&mut self.inner).set_workspace_sandbox_provisioner(provisioner);
        self
    }

    /// Install what keeps conversations in worktrees of their own — same contract as
    /// [`DaemonSessionHost::with_conversation_worktrees`].
    pub fn with_conversation_worktrees(
        mut self,
        source: Arc<
            dyn tddy_subagent_worktree_api::api::conversation_worktrees::ConversationWorktreeSource,
        >,
    ) -> Self {
        self.inner = Arc::new((*self.inner).clone().with_conversation_worktrees(source));
        self
    }

    /// Install what removes, reads and snapshots sessions' worktrees — same contract as
    /// [`DaemonSessionHost::with_host_worktrees`].
    pub fn with_host_worktrees(
        mut self,
        worktrees: Arc<dyn tddy_worktree_service_api::api::host_worktrees::HostWorktrees>,
    ) -> Self {
        self.inner = Arc::new((*self.inner).clone().with_host_worktrees(worktrees));
        self
    }

    /// Install the git sessions' worktrees are cut with — same contract as
    /// [`DaemonSessionHost::with_host_git`].
    pub fn with_host_git(mut self, host_git: Arc<dyn tddy_git_api::api::HostGit>) -> Self {
        self.inner = Arc::new((*self.inner).clone().with_host_git(host_git));
        self
    }

    /// Install what runs and lists sessions' exec tools — same contract as
    /// [`DaemonSessionHost::with_session_tools`].
    pub fn with_session_tools(
        mut self,
        tools: tddy_tool_engine_api::api::session_tools::SessionTools,
    ) -> Self {
        self.inner = Arc::new((*self.inner).clone().with_session_tools(tools));
        self
    }

    pub fn with_staging_base_dir(mut self, staging_base_dir: PathBuf) -> Self {
        Arc::make_mut(&mut self.inner).set_staging_base_dir(staging_base_dir);
        self
    }

    pub fn with_eligible_daemon_source(
        mut self,
        eligible_daemon_source: Arc<dyn crate::multi_host::EligibleDaemonSource>,
    ) -> Self {
        Arc::make_mut(&mut self.inner).set_eligible_daemon_source(eligible_daemon_source);
        self
    }

    pub fn with_roster_keepalive_interval(mut self, interval: std::time::Duration) -> Self {
        Arc::make_mut(&mut self.inner).set_roster_keepalive_interval(interval);
        self
    }
}

/// **Test fixture, never production wiring:** the [`DaemonRpcFamilies`] of a suite that opens a
/// session room without exercising any family served above this crate (`tddy-daemon-rpc`).
///
/// The room it opens serves **none** of those families — an empty set, named for what it is, rather
/// than a production host quietly missing them. A suite that asserts a moved family, through a room
/// or a stack link, belongs in `tddy-daemon-rpc` with the real `RpcHandlers` installed; the panic
/// below is what tells a suite it has strayed there.
pub struct RpcFamiliesNotUnderTest;

impl DaemonRpcFamilies for RpcFamiliesNotUnderTest {
    fn work_queue_handler(&self) -> Arc<dyn WorkQueueHandler> {
        panic!(
            "this suite routed into the PR-stack family through `DaemonRpcFamilies`, which it does \
             not exercise (`RpcFamiliesNotUnderTest`); a suite that does belongs in \
             `tddy-daemon-rpc`, with `RpcHandlers` installed"
        )
    }

    fn service_entries(&self) -> Vec<tddy_rpc::ServiceEntry> {
        Vec::new()
    }
}

impl Deref for TestDaemon {
    type Target = DaemonSessionHost;

    fn deref(&self) -> &Self::Target {
        self.inner.as_ref()
    }
}

#[async_trait]
impl SessionService for TestDaemon {
    type StreamStartSessionStream = crate::SessionStartEventStream;
    type CloseSessionStream = crate::CloseSessionEventStream;
    type WatchSessionsStream = crate::SessionListEventStream;
    type StreamResumeSessionStream = crate::ResumeSessionEventStream;
    type StreamEnsureProjectHomeSessionStream = crate::EnsureProjectHomeSessionEventStream;

    async fn stream_resume_session(
        &self,
        request: Request<tddy_service_interface::proto::session::StreamResumeSessionRequest>,
    ) -> Result<Response<Self::StreamResumeSessionStream>, Status> {
        self.inner
            .session_lifecycle_service()
            .stream_resume_session(request)
            .await
    }

    async fn stream_ensure_project_home_session(
        &self,
        request: Request<tddy_service_interface::proto::session::EnsureProjectHomeSessionRequest>,
    ) -> Result<Response<Self::StreamEnsureProjectHomeSessionStream>, Status> {
        self.inner
            .session_lifecycle_service()
            .stream_ensure_project_home_session(request)
            .await
    }

    async fn list_sessions(
        &self,
        request: Request<ListSessionsRequest>,
    ) -> Result<Response<ListSessionsResponse>, Status> {
        self.inner
            .session_lifecycle_service()
            .list_sessions(request)
            .await
    }

    async fn start_session(
        &self,
        request: Request<StartSessionRequest>,
    ) -> Result<Response<StartSessionResponse>, Status> {
        self.inner
            .session_lifecycle_service()
            .start_session(request)
            .await
    }

    async fn stream_start_session(
        &self,
        request: Request<StartSessionRequest>,
    ) -> Result<Response<Self::StreamStartSessionStream>, Status> {
        self.inner
            .session_lifecycle_service()
            .stream_start_session(request)
            .await
    }

    async fn connect_session(
        &self,
        request: Request<ConnectSessionRequest>,
    ) -> Result<Response<ConnectSessionResponse>, Status> {
        self.inner
            .session_lifecycle_service()
            .connect_session(request)
            .await
    }

    async fn resume_session(
        &self,
        request: Request<ResumeSessionRequest>,
    ) -> Result<Response<ResumeSessionResponse>, Status> {
        self.inner
            .session_lifecycle_service()
            .resume_session(request)
            .await
    }

    async fn ensure_project_home_session(
        &self,
        request: Request<EnsureProjectHomeSessionRequest>,
    ) -> Result<Response<EnsureProjectHomeSessionResponse>, Status> {
        self.inner
            .session_lifecycle_service()
            .ensure_project_home_session(request)
            .await
    }

    async fn signal_session(
        &self,
        request: Request<SignalSessionRequest>,
    ) -> Result<Response<SignalSessionResponse>, Status> {
        self.inner
            .session_lifecycle_service()
            .signal_session(request)
            .await
    }

    async fn delete_session(
        &self,
        request: Request<DeleteSessionRequest>,
    ) -> Result<Response<DeleteSessionResponse>, Status> {
        self.inner
            .session_lifecycle_service()
            .delete_session(request)
            .await
    }

    async fn rename_session(
        &self,
        request: Request<RenameSessionRequest>,
    ) -> Result<Response<RenameSessionResponse>, Status> {
        self.inner
            .session_lifecycle_service()
            .rename_session(request)
            .await
    }

    async fn get_worktree_snapshot(
        &self,
        request: Request<GetWorktreeSnapshotRequest>,
    ) -> Result<Response<GetWorktreeSnapshotResponse>, Status> {
        self.inner
            .session_lifecycle_service()
            .get_worktree_snapshot(request)
            .await
    }

    async fn preview_close_session(
        &self,
        request: Request<PreviewCloseSessionRequest>,
    ) -> Result<Response<CloseSessionPreview>, Status> {
        self.inner
            .session_lifecycle_service()
            .preview_close_session(request)
            .await
    }

    async fn close_session(
        &self,
        request: Request<CloseSessionRequest>,
    ) -> Result<Response<Self::CloseSessionStream>, Status> {
        self.inner
            .session_lifecycle_service()
            .close_session(request)
            .await
    }

    async fn watch_sessions(
        &self,
        request: Request<tddy_service_interface::proto::session::WatchSessionsRequest>,
    ) -> Result<Response<Self::WatchSessionsStream>, Status> {
        self.inner
            .session_lifecycle_service()
            .watch_sessions(request)
            .await
    }

    async fn dismiss_session_start(
        &self,
        request: Request<tddy_service_interface::proto::session::DismissSessionStartRequest>,
    ) -> Result<Response<tddy_service_interface::proto::session::DismissSessionStartResponse>, Status>
    {
        self.inner
            .session_lifecycle_service()
            .dismiss_session_start(request)
            .await
    }
}

/// Build a [`TestDaemon`] wired to `sessions_base` with the standard test resolvers.
///
/// [`TEST_TOKEN`] resolves to [`TEST_USER`]; any other token returns `None`.
pub fn test_service(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: PathBuf,
    assembly: HostAssembly,
) -> TestDaemon {
    TestDaemon {
        inner: new_connection_service(fs, sessions_base, assembly),
    }
}

/// [`test_service`] over `config` (`#hard-stop` 1/5).
pub fn test_service_with_config(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: PathBuf,
    config: DaemonConfig,
    assembly: HostAssembly,
) -> TestDaemon {
    let service = Arc::new(test_host_with_config(fs, sessions_base, config, assembly));
    service.install_sandbox_rpc_bridge();
    TestDaemon { inner: service }
}

/// Block until `host.HostService` lists `peer_instance_id` among this daemon's eligible peers.
///
/// The wait is asked through the RPC, not through the roster behind it: what these suites need to
/// know before they route anything is that the *call* a client would make answers with the peer, and
/// a source that holds a row the handler would not report is exactly the failure worth catching.
///
/// The host service is built here from `service`'s own [`DaemonSessionHost::routing_view`], so
/// the roster this waits on is the one the connection service will classify the subsequent route
/// against. Two sources would let this return on a peer the route then cannot find.
///
/// Panics with the list that *was* returned rather than a bare timeout: "these three daemons were
/// visible and yours was not" is a different bug report from "nothing happened".
pub async fn wait_until_peer_discovered(
    service: &DaemonSessionHost,
    session_token: &str,
    peer_instance_id: &str,
    timeout: std::time::Duration,
) {
    use tddy_service_interface::proto::host::HostService as _;

    // The service's *own* config, roster and token resolver — so a token this suite already uses
    // resolves here exactly as it does on the call being waited for. `tddy_data_dir` is irrelevant:
    // `ListEligibleDaemons` reads no filesystem, and a path that does not exist is a clearer
    // statement of that than a tempdir nothing writes to.
    let (config, eligible, user_resolver) = service.routing_view();
    let hosts = tddy_host_service::HostServiceImpl::new(
        config,
        std::path::Path::new("/nonexistent-list-eligible-daemons-reads-no-files"),
        user_resolver,
        std::sync::Arc::clone(&service.fs),
    )
    .with_eligible_daemon_source(eligible);

    let deadline = std::time::Instant::now() + timeout;
    loop {
        let daemons = hosts
            .list_eligible_daemons(tddy_rpc::Request::direct(
                tddy_service_interface::proto::host::ListEligibleDaemonsRequest {
                    session_token: session_token.to_string(),
                },
            ))
            .await
            .expect("ListEligibleDaemons")
            .into_inner()
            .daemons;
        if daemons.iter().any(|d| d.instance_id == peer_instance_id) {
            return;
        }
        let visible: Vec<String> = daemons.into_iter().map(|d| d.instance_id).collect();
        assert!(
            std::time::Instant::now() < deadline,
            "daemon {peer_instance_id} never appeared in ListEligibleDaemons within {timeout:?}; \
             visible instead: {visible:?}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    }
}

/// Every coordinate a daemon's RPC participant answers a *forwarded* call on — what a room
/// participant for `service` is built from.
///
/// One helper rather than one per suite. Which coordinates a peer serves is a fact about the
/// daemon, not about the suite that pins a forward, and a peer that does not mount a coordinate
/// answers a forward to it with `Unknown service` — so four copies of this list is how three
/// cross-host suites came to still be serving `the pre-unbundle monolithic RPC coordinate` alone after
/// `#unbundle` node 6 moved the thirteen session-file RPCs onto
/// `session_files.SessionFilesService`.
///
/// The production roster is `runtime::build`'s, which mounts these two among several more; the
/// extras are the ones no forward in these suites addresses, and each needs wiring a test daemon
/// does not have.
///
/// The families served above this crate are whatever `service` was given as its
/// [`DaemonRpcFamilies`]; a host never given any panics here, as its room would refuse.
///
/// Joining a room with it is a transport's business: the suites that do join through LiveKit's own
/// participant, from `tddy-daemon`'s tests.
#[must_use]
pub fn daemon_rpc_roster(service: &Arc<DaemonSessionHost>) -> tddy_rpc::MultiRpcService {
    tddy_rpc::MultiRpcService::new(
        vec![
            service.session_files_entry(),
            service.session_agents_entry(),
            service.activity_entry(),
            service.session_lifecycle_entry(),
        ]
        .into_iter()
        .chain(
            service
                .rpc_families()
                .expect("a daemon serving forwarded calls needs its RPC families installed")
                .service_entries(),
        )
        .collect(),
    )
}
