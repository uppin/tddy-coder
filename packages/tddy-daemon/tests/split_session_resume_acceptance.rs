//! Acceptance: resuming a **split** session — the agent runs here, its worktree lives on another
//! daemon.
//!
//! PRD: `docs/ft/daemon/remote-managed-worktree.md` § Resume,
//! `docs/ft/daemon/session-agent-roster.md` § Tool replacement (AC25).
//!
//! Nothing about a split session's tool transport survives a stop. The `TDDY_REMOTE_*` environment
//! was injected into a process that has exited, the join token it carried is scoped to a TTL that
//! may have elapsed, and there is no `repo_path` on this host to fall back to. All of it has to be
//! re-derived on resume from the one durable part — the `codebase_daemon_instance_id` /
//! `codebase_session_id` pairing in `.session.yaml`.
//!
//! The roster is not among the durable parts. A split session's own `.session.yaml` never holds
//! one: the roster lives beside the codebase, on the workspace session the pairing names, and the
//! agent attached at minute forty is recorded only there. So a resume **contacts the codebase
//! daemon** — which is why these tests stand up two real daemons in a real common room rather than
//! one daemon and a hand-written file. There is no seam to fake it at: the flags Claude is spawned
//! with are fixed for the life of the process, and a resume that assumed an empty roster because a
//! peer was unreachable would hand the main agent back, pre-approved, exactly the tools the
//! operator took away from it.
//!
//! What is real here is the PTY spawn, so the assertions read the environment and argv of the
//! process that was actually launched rather than an intermediate the daemon could get right on its
//! own and hand over wrong.
//!
//! These need the LiveKit testkit container (Docker or `LIVEKIT_TESTKIT_WS_URL`) and are
//! `#[serial]` so they own it alone.

mod daemon_rpc_participant;
mod peer_discovery;

use peer_discovery::wait_until_peer_discovered;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use serial_test::serial;
use tddy_core::session_agent::SessionAgentRecord;
use tddy_core::session_metadata::{write_session_metadata_on, SessionMetadata};
use tddy_daemon::common_room_key_directory::{advertised_signing_key, CommonRoomKeyDirectory};
use tddy_daemon::config::DaemonConfig;
use tddy_daemon::runtime::{spawn_common_room_discovery_task, split_room_hosting};
use tddy_daemon_auth::DaemonSigningKey;
use tddy_daemon_auth_session_tokens::{SessionTokens, StandaloneKeyDirectory};
use tddy_daemon_livekit::livekit_peer_discovery::{
    CommonRoomPeerRegistry, LiveKitDiscoveryHandles, LiveKitEligibleDaemonSource,
};
use tddy_daemon_livekit::room_tokens::room_token_minter;
use tddy_github::GitHubUser;
use tddy_livekit_testkit::LiveKitTestkit;
use tddy_rpc::Request;
use tddy_service::proto::session::{ResumeSessionRequest, SessionService as SessionServiceTrait};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_testing_commons::stub_scripts::{a_stub_agent_script, read_recorded_argv};
use tddy_testing_commons::wait::eventually_blocking;

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// The LiveKit credential both daemons' `livekit:` blocks hold. It signs room JWTs and nothing
/// else: session tokens are signed with each daemon's own key.
const LK_API_SECRET: &str = "secret";
const MODEL: &str = "claude-opus-5";
const PROJECT_ID: &str = "split-resume-proj";
/// The session on this daemon — the one being resumed.
const AGENT_SESSION_ID: &str = "0199aaaa-0000-7000-8000-00000000000a";
/// The paired `workspace` session on the codebase daemon, whose worktree the agent works in.
const CODEBASE_SESSION_ID: &str = "0199bbbb-0000-7000-8000-00000000000b";
/// The daemon holding the codebase, the worktree and the roster.
///
/// Deliberately not `split-agent-…`: that prefix is reserved for a split session's *agent*
/// participant and is refused as a daemon advertisement, so a daemon named that way would never be
/// discovered (`livekit_peer_discovery::eligible_daemon_from_participant_fields`).
const CODEBASE_INSTANCE_ID: &str = "split-resume-workstation-b";
/// This daemon — the one resuming the session, hosting its room, and running the agent.
const FACILITATING_INSTANCE_ID: &str = "split-resume-laptop-a";
/// The common room both daemons meet in, named afresh for each run of this suite. The LiveKit
/// server is shared with every other checkout running these suites against the same testkit
/// container, and daemons with this suite's fixed instance ids in a fixed room would discover — and
/// collide with — another run's.
fn the_common_room() -> &'static str {
    static NAME: OnceLock<String> = OnceLock::new();
    NAME.get_or_init(|| format!("split-resume-room-{}", uuid::Uuid::new_v4()))
}

/// The exec-catalog tool the roster's agent takes over in the withdrawal test. `Grep` because it has
/// a native Claude built-in of the same name, so both routes to it are observable in one argv.
const WITHDRAWN_TOOL: &str = "Grep";

/// Lifetime the daemon mints a split agent's join token with (`split_session::SPLIT_AGENT_TOKEN_TTL`).
/// Spelled out rather than imported so that shortening the production TTL fails these tests instead
/// of silently moving the expectation with it.
const EXPECTED_TOKEN_TTL: Duration = Duration::from_secs(86_400);

/// Ceiling on waiting for the spawned stub to record its environment, not an expected duration:
/// locally the file appears in well under a second, and this only guards a PTY spawn starved under
/// a parallel test run.
const STUB_RECORD_TIMEOUT: Duration = Duration::from_secs(10);

/// 45s: both daemons publish their advertisement on the common room's own metadata cadence, and a
/// cold LiveKit container has to accept every participant first.
const PEER_DISCOVERY_TIMEOUT: Duration = Duration::from_secs(45);

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

/// A daemon's signing identity, by instance id. Kept in a directory this test process owns, so
/// each daemon in this suite keeps one identity across its tests — as a real one keeps it across
/// restarts — and the caller token below, minted once, stays verifiable; and so no run signs with
/// a key another run, or another checkout sharing the target directory, left behind.
fn the_signing_key_of(instance_id: &str) -> DaemonSigningKey {
    static KEYS: OnceLock<tempfile::TempDir> = OnceLock::new();
    let keys = KEYS.get_or_init(|| tempfile::tempdir().expect("a directory for this run's keys"));
    DaemonSigningKey::load_or_generate_on(
        &tddy_fs::DiskFs,
        &keys.path().join(format!("{instance_id}-signing_key.pem")),
    )
    .expect("a daemon generates its keypair")
}

/// The credential the browser presents on `ResumeSession`, signed by this daemon — the one the
/// operator signed in on — so the agent's own credential can be minted from the identity it proves.
/// Minted once and shared, because the request and the daemons' user resolvers have to agree on the
/// very same string — and the routed roster read carries this token to the codebase host, which
/// authorizes the session directory it reads with it.
fn a_caller_token() -> &'static str {
    static TOKEN: OnceLock<String> = OnceLock::new();
    TOKEN.get_or_init(|| {
        the_signing_key_of(FACILITATING_INSTANCE_ID)
            .signer()
            .mint_access(&GitHubUser {
                id: 4242,
                login: current_os_user(),
                avatar_url: "https://avatars.githubusercontent.com/u/4242?v=4".to_string(),
                name: "Test User".to_string(),
            })
    })
}

/// The OS user the test process runs as: a real, resolvable user, so the claude-cli spawn needs no
/// privilege drop.
fn current_os_user() -> String {
    tddy_testing_commons::os_user::this_os_user().name
}

/// The identity a daemon actually serves `the pre-unbundle monolithic RPC coordinate` on. Fixed `daemon-` prefix,
/// not a lookup — see `docs/ft/web/daemon-selector-livekit-rpc.md`.
fn rpc_identity(instance_id: &str) -> String {
    format!("daemon-{instance_id}")
}

/// A stub `claude` that dumps its environment and its argv, then holds its PTY open.
///
/// Each record is written to a temp file and `mv -f`d into place rather than appended, so a reader
/// polling it sees either nothing or the whole record, never a half-written one that would look like
/// the daemon having built the wrong command line.
fn a_claude_stub_recording_its_launch(dir: &Path, env_file: &Path, argv_file: &Path) -> PathBuf {
    let target = env_file.display();
    a_stub_agent_script(dir, "stub-claude.sh")
        .with_prelude(&format!(
            "env > \"{target}.tmp.$$\"\nmv -f \"{target}.tmp.$$\" \"{target}\""
        ))
        .recording_argv_to(argv_file)
        .then_reading_stdin()
        .build()
}

/// A daemon that can wire a split session: LiveKit credentials for the real common room, and a
/// spawnable `claude`.
fn a_daemon_config(ws_url: &str, instance_id: &str) -> (tempfile::TempDir, DaemonConfig) {
    let dir = tempfile::tempdir().unwrap();
    let user = current_os_user();
    let common_room = the_common_room();
    let yaml = format!(
        r#"
daemon_instance_id: "{instance_id}"
allowed_tools:
  - path: /bin/true
    label: true
livekit:
  enabled: true
  url: {ws_url}
  api_key: devkey
  api_secret: {LK_API_SECRET}
  common_room: {common_room}
"#
    );
    let config_path = dir.path().join("daemon.yaml");
    std::fs::write(&config_path, yaml).unwrap();
    std::fs::write(
        dir.path().join("users.yaml"),
        format!("- github_user: \"{user}\"\n  os_user: \"{user}\"\n"),
    )
    .unwrap();
    let config = tddy_daemon_kernel::config::DaemonConfig::load_on(&tddy_fs::DiskFs, &config_path)
        .expect("config must parse");
    (dir, config)
}

/// A service wired to the real common room, so it can be discovered as a peer and can route a call
/// to one.
fn a_service(
    config: DaemonConfig,
    sessions_base: PathBuf,
    claude_binary: &Path,
    agent_overrides: &Path,
) -> DaemonSessionHost {
    let key = the_signing_key_of(
        config
            .daemon_instance_id
            .as_deref()
            .expect("a split fixture names its daemon"),
    );
    let tddy_data_dir = sessions_base.clone();
    let resolver: SessionsBaseResolver = Arc::new(move |_| Some(sessions_base.clone()));
    let resolved_user = current_os_user();
    let user_resolver: UserResolver =
        Arc::new(move |token| (token == a_caller_token()).then(|| resolved_user.clone()));

    let config_arc = Arc::new(config.clone());
    let registry = Arc::new(CommonRoomPeerRegistry::new());
    let room_slot = Arc::new(tokio::sync::RwLock::new(None));
    let directory = Arc::new(CommonRoomKeyDirectory::new(Arc::clone(&registry)));
    let advertised = advertised_signing_key(&key);
    let tokens = SessionTokens::new(key.signer(), directory);
    spawn_common_room_discovery_task(
        config_arc.clone(),
        registry.clone(),
        room_slot.clone(),
        advertised,
        None,
        None,
    );
    let eligible: Arc<dyn tddy_host_service::multi_host::EligibleDaemonSource> = Arc::new(
        LiveKitEligibleDaemonSource::new(config_arc, registry, room_slot.clone()),
    );

    let service = DaemonSessionHost::new(
        tddy_fs_testing::disk_fs(),
        config.clone(),
        resolver,
        tddy_data_dir,
        user_resolver,
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        tddy_daemon_livekit::peer_routing::peer_routing_over(
            &config,
            Some(LiveKitDiscoveryHandles {
                eligible_daemon_source: eligible,
                common_room_livekit_room: room_slot,
            }),
        ),
        Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
        Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
        tddy_session_lifecycle::test_util::coding_agents_with_binaries_over(
            &tddy_fs_testing::disk_fs(),
            tddy_actions_testing::a_tool_host_with_envs_on(std::sync::Arc::new(tddy_fs::DiskFs)),
            agent_overrides,
            &[("claude", claude_binary)],
        ),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_session_files(Arc::new(
        tddy_session_files::host_session_files::SessionFilesOnHost {
            manifests: Arc::new(tddy_session_lifecycle::test_util::NoKnownRecipes),
        },
    ))
    .with_host_git(std::sync::Arc::new(tddy_git::GitCli))
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ))
    .with_session_tokens(tokens);
    let rooms = Arc::new(tddy_daemon_livekit::session_room::SessionRoomRegistry::new(
        tddy_workspace_bins::git_stub::git_program(),
        tddy_fs_testing::disk_fs(),
        Arc::new(tddy_worktree_service::host_worktrees::GitHostWorktrees),
    ));
    let service = daemon_rpc_participant::with_the_livekit_room_ports(
        service,
        Arc::clone(&rooms),
        Arc::new(tddy_daemon_livekit::session_admission_service::SessionAdmissionRegistry::new()),
    );
    // The split-room port the daemon installs, over this host's own room registry.
    let split_rooms = split_room_hosting(
        service.config(),
        rooms,
        room_token_minter(service.config().livekit.as_ref()),
    );
    tddy_daemon_rpc::RpcHandlers::install(service.with_split_rooms(split_rooms)).0
}

/// Serve a daemon on the common room under its production identity — the one `forward_to_peer`
/// addresses. Without this the routed roster read reaches nobody.
///
/// Which coordinates it serves is [`daemon_rpc_participant::serve_daemon_rpc_participant`]'s answer rather than
/// this suite's: a resume forwards a `the pre-unbundle monolithic RPC coordinate` roster read *and* the
/// `session_files.SessionFilesService` context reads the agent host prefetches from the codebase
/// host, and a suite-local list is how one of them stops being served.
async fn serve_on_the_common_room(
    livekit: &LiveKitTestkit,
    ws_url: &str,
    instance_id: &str,
    service: Arc<DaemonSessionHost>,
) -> tokio::task::JoinHandle<()> {
    let token = livekit
        .generate_token(the_common_room(), &rpc_identity(instance_id))
        .expect("LiveKit token for a daemon's RPC participant");
    daemon_rpc_participant::serve_daemon_rpc_participant(ws_url, &token, &service).await
}

/// `eventually_awaiting` rather than a hand-rolled poll: when the peer never shows up it panics with
/// the list that *was* returned, which is the difference between "timed out" and "these daemons were
/// visible and yours was not".
///
/// Asked through `host.HostService`, which is where `ListEligibleDaemons` lives since `#unbundle`
/// node 1, and against this service's own roster — see [`wait_until_peer_discovered`].
async fn wait_until_discovered(service: &DaemonSessionHost, peer_instance_id: &str) {
    wait_until_peer_discovered(
        service,
        a_caller_token(),
        peer_instance_id,
        PEER_DISCOVERY_TIMEOUT,
    )
    .await;
}

/// A stopped split session as `StartSession` left it: paired with a workspace session on another
/// daemon, and with **no** `repo_path`, because there is no repository on this host. Its own roster
/// is empty and always will be — a split session's agents are recorded beside the codebase.
fn a_stopped_split_session() -> SessionMetadata {
    SessionMetadata {
        owner_subject: None,
        display_name: None,
        effort: None,
        session_id: AGENT_SESSION_ID.to_string(),
        project_id: PROJECT_ID.to_string(),
        created_at: "2026-08-13T10:00:00Z".to_string(),
        updated_at: "2026-08-13T10:05:00Z".to_string(),
        status: "inactive".to_string(),
        repo_path: None,
        pid: None,
        tool: None,
        livekit_room: None,
        pending_elicitation: false,
        previous_session_id: None,
        session_type: Some("claude-cli".to_string()),
        model: Some(MODEL.to_string()),
        cursor_chat_id: None,
        harness_resume_token: None,
        activity_status: None,
        hook_token: None,
        sandbox: None,
        agent: None,
        recipe: None,
        agents: Vec::new(),
        agents_rev: 0,
        legacy_specialized_agents: Vec::new(),
        codebase_daemon_instance_id: Some(CODEBASE_INSTANCE_ID.to_string()),
        codebase_session_id: Some(CODEBASE_SESSION_ID.to_string()),
        agent_daemon_instance_id: None,
        agent_session_id: None,
        ssh_config_host: None,
        target: None,
        managed_codebase: false,
        session_role: None,
        tmux_session: None,
        orchestration_mark: None,
        agent_conversations: Vec::new(),
    }
}

/// The workspace session on the codebase daemon that holds the split session's worktree — and its
/// agent roster.
///
/// `repo_path` is a real directory, because a resume reads the project's guidance out of it before
/// it relaunches the agent: a split session whose codebase host cannot be reached does not resume,
/// exactly as it does not start (`docs/ft/daemon/agent-context-sync.md` AC24).
fn a_workspace_session_holding(
    agents: Vec<SessionAgentRecord>,
    worktree: &Path,
) -> SessionMetadata {
    let agents_rev = agents.len() as u64;
    SessionMetadata {
        session_id: CODEBASE_SESSION_ID.to_string(),
        session_type: Some("workspace".to_string()),
        status: "active".to_string(),
        repo_path: Some(worktree.to_string_lossy().into_owned()),
        agents,
        agents_rev,
        codebase_daemon_instance_id: None,
        codebase_session_id: None,
        ..a_stopped_split_session()
    }
}

/// An agent on the codebase host's roster that takes `tool` over from the main agent.
///
/// `codebase_session_id: None` because this agent's owner *is* the daemon holding the roster, so it
/// works the real worktree rather than a clone.
fn an_agent_withdrawing(tool: &str) -> SessionAgentRecord {
    SessionAgentRecord {
        agent_id: format!("fastcontext@{CODEBASE_INSTANCE_ID}"),
        name: "fastcontext".to_string(),
        daemon_instance_id: CODEBASE_INSTANCE_ID.to_string(),
        label: Some("FastContext".to_string()),
        model: "microsoft/FastContext-1.0-4B-RL".to_string(),
        replaces: vec![tool.to_string()],
        tools: vec![tool.to_string()],
        codebase_session_id: None,
        kind: Default::default(),
        harness: None,
        placement: Default::default(),
    }
}

/// Everything a resume needs across both hosts, plus the files the relaunched agent records its
/// launch to.
struct ResumedSplitSession {
    env_file: PathBuf,
    /// The resumed session's dir: where its pointer and wrapper live.
    session_dir: PathBuf,
    /// The daemon running the agent, which a delete is sent to.
    agent_service: Arc<DaemonSessionHost>,
    argv_file: PathBuf,
    livekit_url: String,
    _agent_rpc_run: tokio::task::JoinHandle<()>,
    _codebase_rpc_run: tokio::task::JoinHandle<()>,
    _livekit: LiveKitTestkit,
    _agent_sessions: tempfile::TempDir,
    _codebase_sessions: tempfile::TempDir,
    _stubs: tempfile::TempDir,
    _agent_config: tempfile::TempDir,
    _codebase_config: tempfile::TempDir,
    _agent_host: AnAgentHost,
    _no_overrides: tempfile::TempDir,
}

impl ResumedSplitSession {
    /// The environment of the process the daemon actually launched.
    fn agent_env(&self) -> Vec<(String, String)> {
        let path = self.env_file.clone();
        eventually_blocking(
            "the relaunched agent to record its environment",
            STUB_RECORD_TIMEOUT,
            move || {
                let recorded = std::fs::read_to_string(&path)
                    .map_err(|e| format!("{} not readable yet: {e}", path.display()))?;
                Ok(recorded
                    .lines()
                    .filter_map(|line| line.split_once('='))
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect::<Vec<_>>())
            },
        )
    }

    /// The `TDDY_*` variables of the session's tool transport (`TDDY_REMOTE_*`, the roster seed)
    /// the launched process carried — the agent's own environment, as opposed to its tool server's.
    fn transport_vars_in_the_agent_env(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .agent_env()
            .into_iter()
            .map(|(name, _)| name)
            .filter(|name| {
                name.starts_with("TDDY_REMOTE_") || name == "TDDY_SESSION_AGENT_ROSTER_SEED"
            })
            .collect();
        names.sort();
        names
    }

    /// The `env` block the relaunched agent's MCP config registers `tddy-tools` with: where the
    /// session's tool transport is handed over (`#agent-tools 25/28`).
    fn tool_server_env(&self) -> std::collections::BTreeMap<String, String> {
        let config_path = self
            .agent_flag_values("--mcp-config")
            .into_iter()
            .next()
            .expect("the relaunched agent names an --mcp-config");
        let config: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(&config_path).expect("the relaunched agent's MCP config"),
        )
        .expect("the MCP config is JSON");
        serde_json::from_value(config["mcpServers"]["tddy-tools"]["env"].clone())
            .expect("tddy-tools is registered with a string env")
    }

    /// `name` as the relaunched agent's tool server is registered with it.
    fn tool_server_env_var(&self, name: &str) -> String {
        let env = self.tool_server_env();
        env.get(name).cloned().unwrap_or_else(|| {
            panic!(
                "the relaunched agent's tool server had no {name}; it was registered with {:?}",
                env.keys().collect::<Vec<_>>()
            )
        })
    }

    /// The pointer the resumed agent's session dir holds, once it is there.
    fn the_session_dirs_pointer(&self) -> tddy_core::session_pointer::SessionPointer {
        let path = self
            .session_dir
            .join(tddy_core::session_pointer::SESSION_POINTER_FILENAME);
        eventually_blocking(
            "the resumed agent's session dir to hold its session pointer",
            STUB_RECORD_TIMEOUT,
            move || {
                let bytes = std::fs::read(&path)
                    .map_err(|e| format!("{} not readable: {e}", path.display()))?;
                serde_json::from_slice(&bytes).map_err(|e| format!("not a pointer: {e}"))
            },
        )
    }

    /// Delete the resumed session through the daemon running its agent.
    async fn delete(&self) {
        self.agent_service
            .delete_session(Request::direct(
                tddy_service::proto::session::DeleteSessionRequest {
                    session_token: a_caller_token().to_string(),
                    session_id: AGENT_SESSION_ID.to_string(),
                },
            ))
            .await
            .expect("the resumed split session is deleted");
    }

    /// The relaunched agent's whole argv.
    fn agent_argv(&self) -> Vec<String> {
        let path = self.argv_file.clone();
        eventually_blocking(
            "the relaunched agent to record its argv",
            STUB_RECORD_TIMEOUT,
            move || read_recorded_argv(&path),
        )
    }

    /// Every value the relaunched agent was given for `flag`, in argv order.
    fn agent_flag_values(&self, flag: &str) -> Vec<String> {
        let path = self.argv_file.clone();
        let flag = flag.to_string();
        eventually_blocking(
            "the relaunched agent to record its argv",
            STUB_RECORD_TIMEOUT,
            move || {
                let argv = read_recorded_argv(&path)?;
                Ok(argv
                    .windows(2)
                    .filter(|pair| pair[0] == flag)
                    .map(|pair| pair[1].clone())
                    .collect::<Vec<_>>())
            },
        )
    }
}

/// Resume the stopped split session against a codebase daemon whose roster holds `agents`.
async fn resume_a_split_session_whose_roster_holds(
    agents: Vec<SessionAgentRecord>,
) -> ResumedSplitSession {
    resume_a_split_session_on(AnAgentHost::without_overrides(), agents).await
}

/// Resume the stopped split session on an agent host whose operator added `flag` to the split
/// agent's `host_agent` variant.
async fn resume_a_split_session_on_a_host_whose_agent_adds(flag: &str) -> ResumedSplitSession {
    resume_a_split_session_on(
        AnAgentHost::adding_to_the_host_agent_variant(flag),
        Vec::new(),
    )
    .await
}

/// The agent host's `<tddyhome>/tools`: empty, or one override of `claude.yaml`.
struct AnAgentHost {
    tools: tempfile::TempDir,
}

impl AnAgentHost {
    fn without_overrides() -> Self {
        Self {
            tools: tempfile::tempdir().unwrap(),
        }
    }

    fn adding_to_the_host_agent_variant(flag: &str) -> Self {
        let builtin = tddy_coding_agent_specs::builtin_specs()
            .into_iter()
            .find(|(path, _)| path.ends_with("/claude.yaml"))
            .map(|(_, yaml)| yaml)
            .expect("claude.yaml is built in");
        let builtin_args = "args: [--strict-mcp-config, --setting-sources, user]";
        assert!(
            builtin.contains(builtin_args),
            "claude.yaml's host_agent variant is the one this override extends"
        );
        let host = Self::without_overrides();
        std::fs::write(
            host.tools.path().join("claude.yaml"),
            builtin.replace(
                builtin_args,
                &format!("args: [--strict-mcp-config, --setting-sources, user, {flag}]"),
            ),
        )
        .unwrap();
        host
    }
}

/// Resume the stopped split session on `agent_host` against a codebase daemon whose roster holds
/// `agents`.
async fn resume_a_split_session_on(
    agent_host: AnAgentHost,
    agents: Vec<SessionAgentRecord>,
) -> ResumedSplitSession {
    let livekit = LiveKitTestkit::start()
        .await
        .expect("LiveKit testkit (Docker or LIVEKIT_TESTKIT_WS_URL)");
    let ws_url = livekit.get_ws_url();

    let stub_dir = tempfile::tempdir().unwrap();
    let env_file = stub_dir.path().join("agent-env.txt");
    let argv_file = stub_dir.path().join("agent-argv.txt");
    let claude_stub = a_claude_stub_recording_its_launch(stub_dir.path(), &env_file, &argv_file);

    // The codebase host: the workspace session the pairing names, and the roster beside it.
    let codebase_sessions = tempfile::tempdir().unwrap();
    let codebase_base = codebase_sessions.path().join(current_os_user());
    let codebase_session_dir = codebase_base.join("sessions").join(CODEBASE_SESSION_ID);
    std::fs::create_dir_all(&codebase_session_dir).unwrap();
    // The checkout the agent works in, holding the one file its guidance sync reads.
    let codebase_worktree = codebase_session_dir.join("worktree");
    std::fs::create_dir_all(&codebase_worktree).unwrap();
    std::fs::write(
        codebase_worktree.join("CLAUDE.md"),
        "# Project rules\n\nAlways run ./test.\n",
    )
    .unwrap();
    write_session_metadata_on(
        &tddy_fs::DiskFs,
        &codebase_session_dir,
        &a_workspace_session_holding(agents, &codebase_worktree),
    )
    .unwrap();
    let (codebase_config_dir, codebase_config) = a_daemon_config(&ws_url, CODEBASE_INSTANCE_ID);
    let no_overrides = tempfile::tempdir().unwrap();
    let codebase_service = Arc::new(a_service(
        codebase_config,
        codebase_base,
        &claude_stub,
        no_overrides.path(),
    ));

    // The agent host: the stopped session, and no repository at all.
    let agent_sessions = tempfile::tempdir().unwrap();
    let agent_base = agent_sessions.path().join(current_os_user());
    let agent_session_dir = agent_base.join("sessions").join(AGENT_SESSION_ID);
    std::fs::create_dir_all(&agent_session_dir).unwrap();
    write_session_metadata_on(
        &tddy_fs::DiskFs,
        &agent_session_dir,
        &a_stopped_split_session(),
    )
    .unwrap();
    let (agent_config_dir, agent_config) = a_daemon_config(&ws_url, FACILITATING_INSTANCE_ID);
    let agent_service = Arc::new(a_service(
        agent_config,
        agent_base,
        &claude_stub,
        agent_host.tools.path(),
    ));

    let codebase_rpc_run = serve_on_the_common_room(
        &livekit,
        &ws_url,
        CODEBASE_INSTANCE_ID,
        codebase_service.clone(),
    )
    .await;
    let agent_rpc_run = serve_on_the_common_room(
        &livekit,
        &ws_url,
        FACILITATING_INSTANCE_ID,
        agent_service.clone(),
    )
    .await;
    wait_until_discovered(&agent_service, CODEBASE_INSTANCE_ID).await;

    agent_service
        .resume_session(Request::direct(ResumeSessionRequest {
            session_token: a_caller_token().to_string(),
            session_id: AGENT_SESSION_ID.to_string(),
            legacy_connect: false,
        }))
        .await
        .expect("a stopped split session must resume");

    ResumedSplitSession {
        env_file,
        session_dir: agent_session_dir,
        agent_service: Arc::clone(&agent_service),
        argv_file,
        livekit_url: ws_url,
        _agent_rpc_run: agent_rpc_run,
        _codebase_rpc_run: codebase_rpc_run,
        _livekit: livekit,
        _agent_sessions: agent_sessions,
        _codebase_sessions: codebase_sessions,
        _stubs: stub_dir,
        _agent_config: agent_config_dir,
        _codebase_config: codebase_config_dir,
        _agent_host: agent_host,
        _no_overrides: no_overrides,
    }
}

/// Resume the stopped split session against a codebase daemon holding no agents.
async fn resume_a_split_session() -> ResumedSplitSession {
    resume_a_split_session_whose_roster_holds(Vec::new()).await
}

/// Seconds-since-epoch of a JWT's `exp` claim, read from the unverified payload.
fn token_expiry_epoch_secs(jwt: &str) -> i64 {
    use base64::Engine;
    let payload = jwt
        .split('.')
        .nth(1)
        .unwrap_or_else(|| panic!("expected a three-part JWT; got {jwt:?}"));
    let decoded = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload)
        .unwrap_or_else(|e| panic!("JWT payload must be base64url: {e}; got {payload:?}"));
    let claims: serde_json::Value = serde_json::from_slice(&decoded)
        .unwrap_or_else(|e| panic!("JWT payload must be JSON: {e}; payload was {payload:?}"));
    claims["exp"]
        .as_i64()
        .unwrap_or_else(|| panic!("JWT must carry an exp claim; claims were {claims}"))
}

fn now_epoch_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock is after the epoch")
        .as_secs() as i64
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn a_resumed_split_agent_is_pointed_at_the_codebase_hosts_session_not_its_own() {
    // Given a stopped split session paired with a workspace session on another daemon
    // When it is resumed
    let resumed = resume_a_split_session().await;

    // Then — the codebase daemon resolves the worktree from its own sessions base by this id, so
    // the agent's own session id would resolve to nothing there. A co-located resume gets this
    // right by accident because both ids name the same thing; a split resume cannot.
    assert_eq!(
        resumed.tool_server_env_var("TDDY_REMOTE_SESSION_ID"),
        CODEBASE_SESSION_ID,
        "the resumed agent must address the workspace session on the codebase host"
    );
}

#[tokio::test]
#[serial]
async fn a_resumed_split_agents_tool_transport_is_rebuilt_from_the_persisted_pairing() {
    // Given a stopped split session whose only record of the pairing is its .session.yaml
    // When it is resumed
    let resumed = resume_a_split_session().await;

    // Then — the transport is rebuilt from the persisted pairing. A resume that dropped it would
    // leave the agent with no route to a worktree at all, since there is no repository on this host
    // to fall back to.
    assert_eq!(
        resumed.tool_server_env_var("TDDY_REMOTE_SERVER_IDENTITY"),
        format!("daemon-{FACILITATING_INSTANCE_ID}"),
        "tool calls are addressed at the host of the room the agent rejoins — this daemon; the \
         codebase daemon serves the common room, not the session's own"
    );
    assert_eq!(
        resumed.tool_server_env_var("TDDY_REMOTE_DAEMON_INSTANCE_ID"),
        CODEBASE_INSTANCE_ID,
        "the resumed agent must name the daemon holding its codebase"
    );
    assert_eq!(
        resumed.tool_server_env_var("TDDY_REMOTE_LIVEKIT_ROOM"),
        tddy_daemon_livekit::session_room::session_room_name(AGENT_SESSION_ID),
        "a resumed agent rejoins its own session's room — the one this daemon hosts as the session's \
         facilitating daemon, not one named after the codebase session on the other host"
    );
    assert_eq!(
        resumed.tool_server_env_var("TDDY_REMOTE_LIVEKIT_URL"),
        resumed.livekit_url,
        "the tool transport dials the configured LiveKit server"
    );
}

#[tokio::test]
#[serial]
async fn a_resumed_split_agent_receives_a_join_token_minted_at_the_resume() {
    // Given a split session stopped long enough for its original token to matter
    // When it is resumed
    let resumed = resume_a_split_session().await;

    // Then — the token is good for a full lifetime measured from *this* moment, not whatever was
    // left of the one the original agent process carried. The persisted pairing is the only durable
    // part of a split session's wiring; the credential is minted afresh every spawn.
    let expiry = token_expiry_epoch_secs(&resumed.tool_server_env_var("TDDY_REMOTE_LIVEKIT_TOKEN"));
    let expected = now_epoch_secs() + EXPECTED_TOKEN_TTL.as_secs() as i64;
    // Wall-clock: the token was minted a moment before this line ran, so its expiry trails the
    // expectation by however long the resume took. 60s covers a starved PTY spawn.
    assert!(
        (expected - expiry) >= 0 && (expected - expiry) <= 60,
        "expected the resumed agent's token to expire around {expected} (now + {}s); it expires at {expiry}, {} seconds off",
        EXPECTED_TOKEN_TTL.as_secs(),
        expected - expiry
    );
}

#[tokio::test]
#[serial]
async fn a_resumed_split_agent_loses_the_tools_the_codebase_hosts_roster_withdrew() {
    // Given an agent attached after the session started, recorded only on the codebase host
    let resumed =
        resume_a_split_session_whose_roster_holds(vec![an_agent_withdrawing(WITHDRAWN_TOOL)]).await;

    // When the session is resumed — the roster is read back over the common room

    // Then the withdrawn tool is unreachable, not merely un-pre-approved. Claude's flags are fixed
    // for the life of the process, so this is the only moment the withdrawal can be imposed: a
    // resume that read no roster would hand the main agent the tool the operator gave away.
    let proxied = format!("mcp__tddy-tools__{WITHDRAWN_TOOL}");
    let disallowed = resumed.agent_flag_values("--disallowedTools");
    assert!(
        disallowed.contains(&proxied),
        "the resumed agent must be denied {proxied}; its --disallowedTools were {disallowed:?}"
    );
    let allowed = resumed.agent_flag_values("--allowedTools");
    assert!(
        !allowed.contains(&proxied),
        "the resumed agent must not be pre-approved for {proxied}; its --allowedTools were {allowed:?}"
    );
}

#[tokio::test]
#[serial]
async fn a_resumed_split_agent_keeps_every_tool_when_the_roster_is_empty() {
    // Given a codebase host holding no agents for this session
    let resumed = resume_a_split_session().await;

    // When it is resumed
    // Then the proxied catalog is pre-approved in full. Withdrawal is the roster's doing, so a
    // resume that could not tell "no agents" from "could not ask" would quietly narrow every
    // ordinary split session.
    let proxied = format!("mcp__tddy-tools__{WITHDRAWN_TOOL}");
    let allowed = resumed.agent_flag_values("--allowedTools");
    assert!(
        allowed.contains(&proxied),
        "an unwithdrawn {proxied} must stay pre-approved; --allowedTools were {allowed:?}"
    );
}

/// The agent half of a split session records `sandbox: None` (the codebase half on the other host
/// is the one that is sandboxed). A resume must take the split wiring path — relaunching the
/// configured `claude` with its tool server registered with the rebuilt `TDDY_REMOTE_*` transport
/// — and must **not** route to
/// `resume_sandboxed_claude_cli_session`, which would refuse the session (the agent half has no
/// `repo_path`) and never relaunch anything. The routing decision is observable in the relaunched
/// process's tool-server registration: the split path registers `TDDY_REMOTE_DAEMON_INSTANCE_ID`;
/// the sandboxed path registers none of the `TDDY_REMOTE_*` variables, and would not have spawned
/// the stub at all.
#[tokio::test]
#[serial]
async fn a_split_sessions_agent_half_resumes_through_the_split_path_not_the_sandboxed_runner_path()
{
    // Given a stopped split session whose agent half carries sandbox: None — the only metadata a
    // resume reads to decide between the split and sandboxed branches
    assert_eq!(
        a_stopped_split_session().sandbox,
        None,
        "the agent half of a split session must record sandbox: None, so a resume cannot \
         mistake it for a sandboxed session"
    );

    // When it is resumed — this itself is the guard: a resume that wrongly routed to the
    // sandboxed branch would error on the agent half's missing repo_path rather than relaunch
    let resumed = resume_a_split_session().await;

    // Then — the relaunched agent carries the rebuilt split transport, proving it took the
    // resume_split_wiring path. A sandboxed relaunch would have left every TDDY_REMOTE_* variable
    // unset (and, in fact, would not have spawned the stub to record them).
    assert_eq!(
        resumed.tool_server_env_var("TDDY_REMOTE_DAEMON_INSTANCE_ID"),
        CODEBASE_INSTANCE_ID,
        "a split session whose agent half is sandbox: None must relaunch with the split \
         transport, not the sandboxed runner path"
    );
}

#[tokio::test]
#[serial]
async fn a_resumed_split_agent_process_carries_none_of_its_tool_transport() {
    // Given a stopped split session paired with a workspace session on another daemon
    // When it is resumed
    let resumed = resume_a_split_session().await;

    // Then the relaunched agent's own environment holds none of the session's transport: its
    // tddy-tools server is registered with it, and a process running model-authored code is not
    assert_eq!(
        resumed.transport_vars_in_the_agent_env(),
        Vec::<String>::new(),
        "a resumed split agent must be launched with no TDDY_REMOTE_* or roster seed variable"
    );
}

#[tokio::test]
#[serial]
async fn a_resumed_split_session_renders_the_hosts_agent_spec() {
    // Given an agent host whose operator added a flag to the split agent's host_agent variant
    let resumed = resume_a_split_session_on_a_host_whose_agent_adds(AN_OPERATOR_FLAG).await;

    // When the stopped split session was resumed there

    // Then the agent was relaunched as that host configures it, not as the binary embeds it
    let argv = resumed.agent_argv();
    assert!(
        argv.iter().any(|arg| arg == AN_OPERATOR_FLAG),
        "the resumed split agent must carry the host's override {AN_OPERATOR_FLAG}; argv was {argv:?}"
    );
}

#[tokio::test]
#[serial]
async fn a_resumed_split_agents_session_dir_holds_a_pointer_rewritten_for_it() {
    // Given a stopped split session paired with a workspace session on another daemon
    // When it is resumed
    let resumed = resume_a_split_session().await;

    // Then its context dir holds a pointer naming the transport this resume minted — the same
    // fresh join token its tool server was registered with — owned by the daemon that relaunched it
    let pointer = resumed.the_session_dirs_pointer();
    assert_eq!(
        (
            pointer.remote.get("TDDY_REMOTE_SESSION_ID").cloned(),
            pointer.remote.get("TDDY_REMOTE_LIVEKIT_TOKEN").cloned(),
            pointer.owner,
        ),
        (
            Some(CODEBASE_SESSION_ID.to_string()),
            Some(resumed.tool_server_env_var("TDDY_REMOTE_LIVEKIT_TOKEN")),
            Some(tddy_core::session_pointer::SessionPointerOwner::this_process()),
        )
    );
}

#[tokio::test]
#[serial]
async fn a_deleted_split_session_leaves_no_pointer_behind() {
    // Given a resumed split session whose context dir holds its pointer
    let resumed = resume_a_split_session().await;
    let _ = resumed.the_session_dirs_pointer();

    // When the session is deleted
    resumed.delete().await;

    // Then no pointer is left for a tddy-tools to find
    assert!(
        !resumed
            .session_dir
            .join(tddy_core::session_pointer::SESSION_POINTER_FILENAME)
            .exists(),
        "a deleted split session must leave no session pointer in {}",
        resumed.session_dir.display()
    );
}

/// The flag the overriding agent host's `host_agent` variant adds.
const AN_OPERATOR_FLAG: &str = "--an-operator-flag";

/// How much of the codebase host this daemon can see — the two shapes "unreachable" takes, which
/// the resume must refuse identically.
enum CodebaseHostVisibility {
    /// No multi-host configuration at all: nothing to classify the pairing's daemon against, so the
    /// route is refused before any transport is involved.
    NotRoutable,
    /// The peer is in the eligible list, so the call is routed — and then finds no connected room to
    /// carry it. This is the shape a peer that has gone quiet takes, and the one that could regress
    /// into "the roster came back empty".
    RoutedButUnanswered,
}

/// The eligible list a daemon has when it can name the codebase host but not talk to it.
struct ACommonRoomHoldingTheCodebaseHost;

impl tddy_host_service::multi_host::EligibleDaemonSource for ACommonRoomHoldingTheCodebaseHost {
    fn list_eligible_daemons(&self) -> Vec<tddy_host_service::multi_host::EligibleDaemonInfo> {
        vec![tddy_host_service::multi_host::EligibleDaemonInfo {
            instance_id: tddy_host_service::multi_host::DaemonInstanceId(
                CODEBASE_INSTANCE_ID.to_string(),
            ),
            label: "workstation-b".to_string(),
        }]
    }
}

/// A refused resume, and the evidence that nothing was launched by it.
struct RefusedResume {
    status: tddy_rpc::Status,
    env_file: PathBuf,
    argv_file: PathBuf,
    session_dir: PathBuf,
    _stub_dir: tempfile::TempDir,
    _sessions: tempfile::TempDir,
}

impl RefusedResume {
    /// The status a peer-less route produces, spelled as the caller sees it.
    fn assert_refused_naming_the_codebase_host(&self, expected: tddy_rpc::Code) {
        assert_eq!(
            self.status.code(),
            expected,
            "the refusal must carry {expected:?}; got {:?}",
            self.status
        );
        assert!(
            self.status.message().contains(CODEBASE_INSTANCE_ID),
            "the refusal must name the host it could not reach; got {:?}",
            self.status
        );
    }

    /// Nothing was launched. Both of the stub's records are checked, the environment one included:
    /// it is written *before* the argv (`a_claude_stub_recording_its_launch`), so a resume that
    /// spawned and then failed shows up here even if the argv write had not landed yet.
    fn assert_no_agent_was_launched(&self) {
        assert!(
            !self.env_file.exists(),
            "no agent may be launched by a resume that was refused; {} was written",
            self.env_file.display()
        );
        assert!(
            !self.argv_file.exists(),
            "no agent may be launched by a resume that was refused; {} was written",
            self.argv_file.display()
        );
    }

    /// The session was left as it was found. Unlike the two file checks this is synchronous with the
    /// refusal — the daemon marks a session active on the path that spawns it — so it holds however
    /// far a regressed resume got before failing.
    fn assert_the_session_was_left_stopped(&self) {
        let meta = tddy_core::session_metadata::read_session_metadata_on(
            &tddy_fs::DiskFs,
            &self.session_dir,
        )
        .expect("the refused session must still be readable");
        assert_eq!(meta.status, "inactive");
        assert_eq!(meta.pid, None);
    }
}

/// Resume a stopped split session on a daemon that cannot reach the host its pairing names.
///
/// No LiveKit container: the point is what happens when the peer is *not* there, and both shapes of
/// that are reachable without one.
async fn refuse_a_resume_that_cannot_read_the_roster(
    visibility: CodebaseHostVisibility,
) -> RefusedResume {
    let stub_dir = tempfile::tempdir().unwrap();
    let env_file = stub_dir.path().join("agent-env.txt");
    let argv_file = stub_dir.path().join("agent-argv.txt");
    let claude_stub = a_claude_stub_recording_its_launch(stub_dir.path(), &env_file, &argv_file);

    let sessions = tempfile::tempdir().unwrap();
    let sessions_base = sessions.path().join(current_os_user());
    let session_dir = sessions_base.join("sessions").join(AGENT_SESSION_ID);
    std::fs::create_dir_all(&session_dir).unwrap();
    write_session_metadata_on(&tddy_fs::DiskFs, &session_dir, &a_stopped_split_session()).unwrap();

    let (_config_dir, config) =
        a_daemon_config("ws://livekit.invalid:7880", FACILITATING_INSTANCE_ID);
    let tddy_data_dir = sessions_base.clone();
    let resolver: SessionsBaseResolver = Arc::new(move |_| Some(sessions_base.clone()));
    let resolved_user = current_os_user();
    let user_resolver: UserResolver =
        Arc::new(move |token| (token == a_caller_token()).then(|| resolved_user.clone()));
    let discovery = match visibility {
        CodebaseHostVisibility::NotRoutable => None,
        CodebaseHostVisibility::RoutedButUnanswered => Some(LiveKitDiscoveryHandles {
            eligible_daemon_source: Arc::new(ACommonRoomHoldingTheCodebaseHost),
            common_room_livekit_room: Arc::new(tokio::sync::RwLock::new(None)),
        }),
    };
    let service = DaemonSessionHost::new(
        tddy_fs_testing::disk_fs(),
        config.clone(),
        resolver,
        tddy_data_dir,
        user_resolver,
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        tddy_daemon_livekit::peer_routing::peer_routing_over(&config, discovery),
        Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
        Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
        tddy_session_lifecycle::test_util::coding_agents_with_binaries(
            &tddy_fs_testing::disk_fs(),
            tddy_actions_testing::a_tool_host_with_envs_on(std::sync::Arc::new(tddy_fs::DiskFs)),
            &[("claude", &claude_stub)],
        ),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_session_files(Arc::new(
        tddy_session_files::host_session_files::SessionFilesOnHost {
            manifests: Arc::new(tddy_session_lifecycle::test_util::NoKnownRecipes),
        },
    ))
    .with_host_git(std::sync::Arc::new(tddy_git::GitCli))
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ))
    .with_session_tokens(SessionTokens::new(
        the_signing_key_of(FACILITATING_INSTANCE_ID).signer(),
        Arc::new(StandaloneKeyDirectory),
    ));

    let status = service
        .resume_session(Request::direct(ResumeSessionRequest {
            session_token: a_caller_token().to_string(),
            session_id: AGENT_SESSION_ID.to_string(),
            legacy_connect: false,
        }))
        .await
        .expect_err("a resume that cannot read the roster must be refused");

    RefusedResume {
        status,
        env_file,
        argv_file,
        session_dir,
        _stub_dir: stub_dir,
        _sessions: sessions,
    }
}

/// "The codebase host is unreachable" and "nothing is attached" produce the same empty roster, and
/// reading the second from the first is how a relaunch silently restores a withdrawn tool. A split
/// session whose codebase host cannot be reached has no working tool call in any case.
#[tokio::test]
async fn a_split_session_whose_codebase_host_is_not_routable_is_refused_rather_than_resumed() {
    // Given a daemon with no multi-host configuration at all
    let refused =
        refuse_a_resume_that_cannot_read_the_roster(CodebaseHostVisibility::NotRoutable).await;

    // When it resumes a session paired to a host it cannot classify
    // Then
    refused.assert_refused_naming_the_codebase_host(tddy_rpc::Code::InvalidArgument);
    refused.assert_no_agent_was_launched();
    refused.assert_the_session_was_left_stopped();
}

/// The likelier production shape: the peer is listed in the common room and simply does not answer.
/// The route is taken, so the refusal comes from the transport rather than the classifier — and it
/// must still be a refusal, because this is exactly the path an empty roster could come back on.
#[tokio::test]
async fn a_split_session_whose_codebase_host_does_not_answer_is_refused_rather_than_resumed() {
    // Given a daemon that can name the codebase host but has no room to carry the call
    let refused =
        refuse_a_resume_that_cannot_read_the_roster(CodebaseHostVisibility::RoutedButUnanswered)
            .await;

    // When it resumes the split session
    // Then
    refused.assert_refused_naming_the_codebase_host(tddy_rpc::Code::FailedPrecondition);
    refused.assert_no_agent_was_launched();
    refused.assert_the_session_was_left_stopped();
}
