//! Acceptance: a **split** session's room lives with its agent, and hides where the files are.
//!
//! Product contract: `docs/ft/daemon/session-room.md`.
//!
//! The agent runs on the facilitating daemon; the checkout lives on the codebase daemon. The room is
//! the facilitating daemon's — it is named after the session that daemon owns, it is hosted by that
//! daemon, and every participant addresses that daemon's identity inside it. Both of the things a
//! participant does there therefore have to work across the split without looking any different:
//! reading a file (forwarded to the codebase daemon) and hearing that the checkout moved (measured by
//! asking the codebase daemon).
//!
//! These need the LiveKit testkit container (Docker or `LIVEKIT_TESTKIT_WS_URL`) and are `#[serial]`
//! so they own it alone.

mod daemon_rpc_participant;
mod peer_discovery;

use peer_discovery::wait_until_peer_discovered;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use livekit::prelude::RoomOptions;
use livekit::{Room, RoomEvent};
use prost::Message;
use serial_test::serial;
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_daemon::common_room_key_directory::{advertised_signing_key, CommonRoomKeyDirectory};
use tddy_daemon::runtime::{spawn_common_room_discovery_task, split_room_hosting};
use tddy_daemon_auth::DaemonSigningKey;
use tddy_daemon_auth_session_tokens::SessionTokens;
use tddy_daemon_livekit::livekit_peer_discovery::{
    CommonRoomPeerRegistry, LiveKitDiscoveryHandles, LiveKitEligibleDaemonSource,
};
use tddy_daemon_livekit::room_tokens::room_token_minter;
use tddy_daemon_livekit::session_room::{session_room_name, WORKTREE_ACTIVITY_TOPIC};
use tddy_github::{GitHubUser, TokenKind};
use tddy_livekit::{LiveKitRpcClientFactory, RpcClient};
use tddy_livekit_testkit::LiveKitTestkit;
use tddy_rpc::Request;
use tddy_service::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_service::proto::session::{SessionService as SessionServiceTrait, StartSessionRequest};
use tddy_service::proto::worktree_activity::{WorktreeActivityEvent, WorktreeActivityKind};
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_testing_commons::stub_scripts::a_stub_agent_script;
use tddy_testing_commons::wait::eventually_awaiting;

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// The common room both daemons meet in, named afresh for each fixture — not once per process.
/// The LiveKit server is shared with every other checkout running these suites against the same
/// testkit container, and daemons with this suite's fixed instance ids in a fixed room would
/// discover — and collide with — another run's. The `#[serial]` tests of one binary run one
/// after another, so four daemon generations would otherwise reuse one lobby and fight over the
/// same two identities: a generation's participant leaving as the next joins is a
/// duplicate-identity fight the peer registry reads as the peer's departure.
fn a_common_room() -> String {
    format!("session-room-split-lobby-{}", uuid::Uuid::new_v4())
}
/// The daemon that runs the agent — this session's facilitating daemon, and its room's host.
const AGENT_INSTANCE_ID: &str = "session-room-agent-host";
/// The daemon that holds the checkout. It hosts no room.
const CODEBASE_INSTANCE_ID: &str = "session-room-codebase-host";
const LK_API_KEY: &str = "devkey";
/// The LiveKit credential both daemons' room tokens are minted with — a room credential and
/// nothing more: session tokens are signed with each daemon's own key.
const LK_API_SECRET: &str = "secret";
const TEST_PROJECT_ID: &str = "session-room-split-proj";
const POLL_INTERVAL_MS: u64 = 200;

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

/// The credential the browser presents on every call here, signed by the agent's daemon — the one
/// the operator signed in on. The codebase daemon verifies it, and every credential the agent's
/// daemon mints from it, against the key the agent's daemon advertises in the common room: there is
/// no secret the two share. Minted once and shared, because the requests and the resolvers have to
/// agree on the same string; a split placement mints the agent's own credential from these claims,
/// so an unsigned literal would name an identity no daemon could confirm.
fn a_caller_token() -> &'static str {
    static TOKEN: OnceLock<String> = OnceLock::new();
    TOKEN.get_or_init(|| a_caller_token_signed_by(AGENT_INSTANCE_ID))
}

/// The same operator's credential as the daemon `instance_id` would issue it to them.
fn a_caller_token_signed_by(instance_id: &str) -> String {
    the_signing_key_of(instance_id)
        .signer()
        .mint_access(&GitHubUser {
            id: 4242,
            login: "testuser".to_string(),
            avatar_url: "https://avatars.githubusercontent.com/u/4242?v=4".to_string(),
            name: "Test User".to_string(),
        })
}

/// Resolve the OS user the way a real daemon does: by verifying the credential under the key it
/// names — this daemon's own, or one a peer advertised — and reading the login out of its claims
/// (`auth::build_auth_entries_with`), never by recognising one string. A daemon signs credentials
/// of its own — a session room mints one per poll of a checkout it does not hold — so a resolver
/// that only accepted the browser's exact token would authenticate the caller and nothing the
/// deployment itself issued.
fn a_resolver_verifying_with(tokens: &SessionTokens) -> UserResolver {
    let verifier = Arc::clone(tokens.verifier());
    Arc::new(move |token| {
        verifier
            .verify_now(token)
            .ok()
            .filter(|claims| claims.kind == TokenKind::Access)
            .map(|claims| claims.login)
    })
}

/// Committed before any worktree is cut, so a checkout has a tracked file from the moment its room
/// opens and no test needs a setup commit of its own.
const SEEDED_FILE: &str = "seeded.txt";
const SEEDED_CONTENTS: &str = "one\ntwo\n";

/// The environment variables that tell the agent where its codebase is reachable: which room to
/// join, which participant in it answers tool calls, and which daemon that participant forwards to.
/// Recorded by the stub agent so a test can assert on the wiring the daemon actually handed it.
///
/// The agent process carries no `TDDY_*` variable: the transport is registered on its
/// `tddy-tools --mcp` server and, by variable name, in the `session.json` its session dir holds
/// while it runs (`#session-isolation` 4/5). The stub copies that pointer out through the
/// per-session wrapper first on its `PATH`: the wrapper's directory names the pointer.
const AGENT_POINTER_VIA_WRAPPER: &str = "$(dirname \"$(command -v tddy-tools)\")/../session.json";

/// The `remote` map of the pointer copy at `path`, as a probe: a copy that has not landed yet, or
/// that is not a pointer, is an `Err` naming what was found.
fn read_pointer_remote(path: &Path) -> Result<HashMap<String, String>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("no pointer copy at {}: {e}", path.display()))?;
    let pointer: tddy_core::session_pointer::SessionPointer =
        serde_json::from_str(&text).map_err(|e| format!("not a session pointer ({e}): {text}"))?;
    Ok(pointer.remote.into_iter().collect())
}

/// The identity the agent is told to call in its room.
const SERVER_IDENTITY_ENV: &str = "TDDY_REMOTE_SERVER_IDENTITY";

/// The session id the agent names in a tool call — the codebase daemon's, not its own.
const REMOTE_SESSION_ID_ENV: &str = "TDDY_REMOTE_SESSION_ID";

/// The daemon the room's host forwards a tool call to, to reach the checkout.
const FORWARD_TO_DAEMON_ENV: &str = "TDDY_REMOTE_DAEMON_INSTANCE_ID";

/// A cold container, two daemons discovering each other, and a measurement that crosses the wire
/// once per poll. Ceilings, not expected durations.
const ACTIVITY_TIMEOUT: Duration = Duration::from_secs(45);

/// The split start forwards to the other daemon, which cuts a worktree, before this daemon spawns
/// the agent that writes the record. A ceiling for all of that, not an expected duration.
const AGENT_SPAWN_TIMEOUT: Duration = Duration::from_secs(45);
const CALL_TIMEOUT: Duration = Duration::from_secs(30);
const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(45);

fn rpc_identity(instance_id: &str) -> String {
    format!("daemon-{instance_id}")
}

fn true_bin() -> String {
    ["/bin/true", "/usr/bin/true"]
        .iter()
        .find(|p| Path::new(p).exists())
        .expect("a `true` binary must exist for the tool allowlist")
        .to_string()
}

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

fn git(dir: &Path, args: &[&str]) {
    let output = tddy_workspace_bins::git_stub::command()
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "t@t.com")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "t@t.com")
        .output()
        .expect("git must be on PATH");
    assert!(
        output.status.success(),
        "git {args:?} failed in {dir:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The sha `HEAD` resolves to in `dir`, checked rather than trusted — a snapshot whose git could not
/// run reports an empty `head_commit`, so an unchecked helper would compare one failure to another.
fn head_commit_of(dir: &Path) -> String {
    let output = tddy_workspace_bins::git_stub::command()
        .args(["rev-parse", "HEAD"])
        .current_dir(dir)
        .output()
        .expect("git must be on PATH");
    assert!(
        output.status.success(),
        "git rev-parse HEAD failed in {dir:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let sha = String::from_utf8_lossy(&output.stdout).trim().to_string();
    // Minted by git at commit time — only its shape can be pinned here.
    assert!(
        sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit()),
        "git rev-parse HEAD in {dir:?} answered {sha:?}, which is not a commit sha"
    );
    sha
}

fn create_test_repo_with_origin(dir: &Path) {
    git(dir, &["init", "-b", "main"]);
    git(dir, &["config", "user.email", "t@t.com"]);
    git(dir, &["config", "user.name", "Test"]);
    std::fs::write(dir.join(SEEDED_FILE), SEEDED_CONTENTS).expect("seed the repository");
    git(dir, &["add", SEEDED_FILE]);
    git(dir, &["commit", "-m", "seed"]);
    git(dir, &["remote", "add", "origin", dir.to_str().unwrap()]);
    git(dir, &["push", "-u", "origin", "main"]);
}

fn register_project(projects_dir: &Path, repo_path: &Path) {
    std::fs::create_dir_all(projects_dir).unwrap();
    let yaml = format!(
        "projects:\n  - project_id: {TEST_PROJECT_ID}\n    name: split-proj\n    git_url: \"\"\n    main_repo_path: {}\n",
        repo_path.to_str().unwrap()
    );
    std::fs::write(projects_dir.join("projects.yaml"), yaml).unwrap();
}

fn write_daemon_yaml(
    ws_url: &str,
    instance_id: &str,
    os_user: &str,
    common_room: &str,
) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("daemon.yaml");
    let true_path = true_bin();
    let yaml = format!(
        r#"
daemon_instance_id: {instance_id}
allowed_tools:
  - path: {true_path}
    label: t
session_room:
  poll_interval_ms: {POLL_INTERVAL_MS}
livekit:
  enabled: true
  url: {ws_url}
  api_key: {LK_API_KEY}
  api_secret: {LK_API_SECRET}
  common_room: {common_room}
"#
    );
    std::fs::write(&path, yaml).unwrap();
    std::fs::write(
        dir.path().join("users.yaml"),
        format!("- github_user: \"testuser\"\n  os_user: \"{os_user}\"\n"),
    )
    .unwrap();
    (dir, path)
}

struct Daemon {
    service: Arc<DaemonSessionHost>,
    sessions_base: PathBuf,
    _sessions: tempfile::TempDir,
    _config: tempfile::TempDir,
}

async fn a_daemon(
    ws_url: &str,
    instance_id: &str,
    os_user: &str,
    repo: &Path,
    claude_binary: &str,
    common_room: &str,
) -> Daemon {
    let (config_dir, config_path) = write_daemon_yaml(ws_url, instance_id, os_user, common_room);
    let config = tddy_daemon_kernel::config::DaemonConfig::load_on(&tddy_fs::DiskFs, &config_path)
        .expect("daemon.yaml must load");

    let sessions = tempfile::tempdir().unwrap();
    register_project(&sessions.path().join("projects"), repo);
    let base = sessions.path().to_path_buf();
    let resolver: SessionsBaseResolver = Arc::new(move |_| Some(base.clone()));

    let config_arc = Arc::new(config.clone());
    let registry = Arc::new(CommonRoomPeerRegistry::new());
    let room_slot = Arc::new(tokio::sync::RwLock::new(None));
    // This daemon's identity, advertised on the common room, and a key directory over the peers
    // it discovers there — what lets each daemon verify the other's credentials.
    let key = the_signing_key_of(instance_id);
    let directory = Arc::new(CommonRoomKeyDirectory::new(Arc::clone(&registry)));
    let advertised = advertised_signing_key(&key);
    let tokens = SessionTokens::new(key.signer(), directory);
    let user_resolver = a_resolver_verifying_with(&tokens);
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
        sessions.path().to_path_buf(),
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
        Arc::new(
            tddy_session_lifecycle::claude_cli_session::CliSessionManager::new(
                tddy_fs_testing::disk_fs(),
            ),
        ),
        tddy_session_lifecycle::test_util::coding_agents_with_binaries(
            &tddy_fs_testing::disk_fs(),
            tddy_actions_testing::a_tool_host_with_envs_on(std::sync::Arc::new(tddy_fs::DiskFs)),
            &[("claude", Path::new(claude_binary))],
        ),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_session_tools(tddy_tool_engine::session_tools())
    .with_host_git(std::sync::Arc::new(tddy_git::GitCli))
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ))
    .with_session_files(Arc::new(
        tddy_session_files::host_session_files::SessionFilesOnHost {
            manifests: Arc::new(tddy_session_lifecycle::test_util::NoKnownRecipes),
        },
    ))
    .with_session_tokens(tokens)
    // The worktree operations the daemon's runtime installs.
    .with_host_worktrees(Arc::new(
        tddy_worktree_service::host_worktrees::GitHostWorktrees,
    ));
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
    let service = service.with_split_rooms(split_rooms);

    Daemon {
        service: Arc::new(tddy_daemon_rpc::RpcHandlers::install(service).0),
        sessions_base: sessions.path().to_path_buf(),
        _sessions: sessions,
        _config: config_dir,
    }
}

/// Joins the common room as `daemon-{instance_id}` — the identity a forward addresses — serving
/// every coordinate a forward can name. The coordinate list is
/// [`daemon_rpc_participant::serve_daemon_rpc_participant`]'s rather than this suite's: a split start forwards
/// both a `the pre-unbundle monolithic RPC coordinate` call and the `session_files.SessionFilesService` context
/// reads, and a suite-local list is how one of them stops being served.
async fn serve_rpc_participant(
    livekit: &LiveKitTestkit,
    ws_url: &str,
    instance_id: &str,
    service: Arc<DaemonSessionHost>,
    common_room: &str,
) -> tokio::task::JoinHandle<()> {
    let token = livekit
        .generate_token(common_room, &rpc_identity(instance_id))
        .expect("LiveKit token for a daemon's RPC participant");
    daemon_rpc_participant::serve_daemon_rpc_participant(ws_url, &token, &service).await
}

///
/// Asked through `host.HostService`, which is where `ListEligibleDaemons` lives since `#unbundle`
/// node 1, and against this service's own roster — see [`wait_until_peer_discovered`].
async fn wait_until_discovered(
    service: &DaemonSessionHost,
    session_token: &str,
    peer_instance_id: &str,
) {
    wait_until_peer_discovered(service, session_token, peer_instance_id, DISCOVERY_TIMEOUT).await;
}

/// Both daemons, discovered, plus the split session they were built for.
struct SplitSession {
    /// The session on the facilitating daemon — the one the room is named after.
    session_id: String,
    /// The paired `workspace` session on the codebase daemon, whose worktree holds the files.
    codebase_session_id: String,
    /// The checkout, on the codebase daemon's filesystem.
    worktree: PathBuf,
    /// Where the stub agent records the `TDDY_REMOTE_*` variables it was launched with.
    agent_env_file: PathBuf,
    ws_url: String,
    livekit: LiveKitTestkit,
    _agent: Daemon,
    _codebase: Daemon,
    _agent_rpc: tokio::task::JoinHandle<()>,
    _codebase_rpc: tokio::task::JoinHandle<()>,
    _repo: tempfile::TempDir,
    _stubs: tempfile::TempDir,
}

impl SplitSession {
    async fn start() -> Self {
        let livekit = LiveKitTestkit::start()
            .await
            .expect("LiveKit testkit (Docker or LIVEKIT_TESTKIT_WS_URL)");
        let ws_url = livekit.get_ws_url();
        let os_user = std::env::var("USER").expect("USER required");

        let repo_dir = tempfile::tempdir().unwrap();
        create_test_repo_with_origin(repo_dir.path());

        let stub_dir = tempfile::tempdir().unwrap();
        let agent_env_file = stub_dir.path().join("agent-env");
        let claude_stub = a_stub_agent_script(stub_dir.path(), "stub-claude.sh")
            .with_prelude(&format!(
                "ptr=\"{AGENT_POINTER_VIA_WRAPPER}\" && cp \"$ptr\" \"{target}.tmp.$$\" && mv -f \"{target}.tmp.$$\" \"{target}\"",
                target = agent_env_file.display()
            ))
            .then_reading_stdin()
            .build();
        let claude_stub = claude_stub.to_str().expect("stub path is valid UTF-8");

        let common_room = a_common_room();
        let codebase = a_daemon(
            &ws_url,
            CODEBASE_INSTANCE_ID,
            &os_user,
            repo_dir.path(),
            claude_stub,
            &common_room,
        )
        .await;
        let agent = a_daemon(
            &ws_url,
            AGENT_INSTANCE_ID,
            &os_user,
            repo_dir.path(),
            claude_stub,
            &common_room,
        )
        .await;

        let codebase_rpc = serve_rpc_participant(
            &livekit,
            &ws_url,
            CODEBASE_INSTANCE_ID,
            codebase.service.clone(),
            &common_room,
        )
        .await;
        let agent_rpc = serve_rpc_participant(
            &livekit,
            &ws_url,
            AGENT_INSTANCE_ID,
            agent.service.clone(),
            &common_room,
        )
        .await;

        wait_until_discovered(&agent.service, a_caller_token(), CODEBASE_INSTANCE_ID).await;
        // Asked with a credential the codebase daemon issued itself: until it has discovered the
        // agent's daemon it has not learned that daemon's key, so the agent-signed caller token
        // would be refused for the very reason this wait exists.
        wait_until_discovered(
            &codebase.service,
            &a_caller_token_signed_by(CODEBASE_INSTANCE_ID),
            AGENT_INSTANCE_ID,
        )
        .await;

        let started = agent
            .service
            .start_session(Request::direct(StartSessionRequest {
                session_token: a_caller_token().to_string(),
                project_id: TEST_PROJECT_ID.to_string(),
                session_type: "claude-cli".to_string(),
                model: "claude-opus-5".to_string(),
                managed_codebase: true,
                codebase_daemon_instance_id: CODEBASE_INSTANCE_ID.to_string(),
                ..Default::default()
            }))
            .await
            .expect("a split session must start")
            .into_inner();

        let agent_meta = tddy_core::read_session_metadata_on(
            &tddy_fs::DiskFs,
            &unified_session_dir_path(&agent.sessions_base, &started.session_id),
        )
        .expect("the agent session's metadata must be readable");
        let codebase_session_id = agent_meta
            .codebase_session_id
            .expect("a split session records the workspace session holding its codebase");
        let worktree = PathBuf::from(
            tddy_core::read_session_metadata_on(
                &tddy_fs::DiskFs,
                &unified_session_dir_path(&codebase.sessions_base, &codebase_session_id),
            )
            .expect("the workspace session's metadata must be readable")
            .repo_path
            .expect("the workspace session records its worktree"),
        );

        Self {
            session_id: started.session_id,
            codebase_session_id,
            worktree,
            agent_env_file,
            ws_url,
            livekit,
            _agent: agent,
            _codebase: codebase,
            _agent_rpc: agent_rpc,
            _codebase_rpc: codebase_rpc,
            _repo: repo_dir,
            _stubs: stub_dir,
        }
    }

    /// The room the facilitating daemon hosts for this session.
    fn room(&self) -> String {
        session_room_name(&self.session_id)
    }

    /// The wiring the agent was actually launched with: the `remote` transport of the session
    /// pointer found in the spawned agent's working directory.
    ///
    /// Read off the spawned agent rather than by calling the wiring helper: the start path builds
    /// this itself, so a test that re-derived it would pin a contract the running agent does not
    /// necessarily get.
    async fn agent_wiring(&self) -> HashMap<String, String> {
        eventually_awaiting(
            "the split agent to record the environment it was launched with",
            AGENT_SPAWN_TIMEOUT,
            || async { read_pointer_remote(&self.agent_env_file) },
        )
        .await
    }
}

// ---------------------------------------------------------------------------
// A participant of the session room
// ---------------------------------------------------------------------------

struct AgentProbe {
    room: Arc<Room>,
    activity: tokio::sync::mpsc::UnboundedReceiver<WorktreeActivityEvent>,
}

impl AgentProbe {
    async fn join(split: &SplitSession, identity: &str) -> Self {
        let token = split
            .livekit
            .generate_token(&split.room(), identity)
            .expect("LiveKit token for an agent probe");
        let (room, events) = Room::connect(&split.ws_url, &token, RoomOptions::default())
            .await
            .unwrap_or_else(|e| panic!("probe {identity} must join {}: {e}", split.room()));
        Self {
            room: Arc::new(room),
            activity: spawn_activity_subscription(events),
        }
    }

    /// An RPC client aimed at the *facilitating* daemon — the only identity a participant of this
    /// room ever addresses, whichever host the files are on.
    fn rpc_to_facilitating_daemon(&self) -> RpcClient {
        LiveKitRpcClientFactory::for_room(self.room.clone()).client(rpc_identity(AGENT_INSTANCE_ID))
    }

    /// An RPC client aimed at whichever identity the caller names, for a test that takes the
    /// identity from the agent's own wiring instead of restating it.
    fn rpc_to(&self, identity: &str) -> RpcClient {
        LiveKitRpcClientFactory::for_room(self.room.clone()).client(identity.to_string())
    }

    /// Who else is in the room, as this probe sees it.
    fn remote_identities(&self) -> Vec<String> {
        let mut identities: Vec<String> = self
            .room
            .remote_participants()
            .values()
            .map(|p| p.identity().to_string())
            .collect();
        identities.sort();
        identities
    }

    /// The next `commit` event, discarding other kinds.
    ///
    /// Discarding rather than asserting on the first arrival: a checkout can legitimately report a
    /// files-changed event alongside a commit, and this test is about the commit crossing the wire.
    async fn next_commit(&mut self) -> WorktreeActivityEvent {
        let deadline = tokio::time::Instant::now() + ACTIVITY_TIMEOUT;
        let mut seen = Vec::new();
        loop {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            let event = tokio::time::timeout(remaining, self.activity.recv())
                .await
                .unwrap_or_else(|_| {
                    panic!("no commit event arrived within {ACTIVITY_TIMEOUT:?}; saw {seen:?}")
                })
                .expect("the activity subscription must stay open");
            if event.kind() == WorktreeActivityKind::Commit {
                return event;
            }
            seen.push(event.kind());
        }
    }
}

fn spawn_activity_subscription(
    mut events: tokio::sync::mpsc::UnboundedReceiver<RoomEvent>,
) -> tokio::sync::mpsc::UnboundedReceiver<WorktreeActivityEvent> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Some(event) = events.recv().await {
            let RoomEvent::DataReceived { payload, topic, .. } = event else {
                continue;
            };
            if topic.as_deref() != Some(WORKTREE_ACTIVITY_TOPIC) {
                continue;
            }
            let decoded = WorktreeActivityEvent::decode(&payload[..])
                .expect("a worktree.activity payload must decode as a WorktreeActivityEvent");
            if tx.send(decoded).is_err() {
                return;
            }
        }
    });
    rx
}

/// The checkout a tool call is about: which session holds it, and which daemon the call must be
/// forwarded to in order to reach it. Both come from the agent's wiring in production, so a test
/// that takes them from there passes this rather than restating either.
struct CodebaseTarget {
    session_id: String,
    daemon_instance_id: String,
}

impl CodebaseTarget {
    /// The pairing this harness set up, for a test asserting on the room rather than on the wiring.
    fn known_to_the_harness(session_id: &str) -> Self {
        Self {
            session_id: session_id.to_string(),
            daemon_instance_id: CODEBASE_INSTANCE_ID.to_string(),
        }
    }

    /// The pairing the daemon handed the agent, read off the agent's own environment.
    fn as_the_agent_was_wired(wiring: &HashMap<String, String>) -> Self {
        Self {
            session_id: wiring[REMOTE_SESSION_ID_ENV].clone(),
            daemon_instance_id: wiring[FORWARD_TO_DAEMON_ENV].clone(),
        }
    }
}

async fn read_file_in_room(
    client: &RpcClient,
    codebase: &CodebaseTarget,
    path: &str,
) -> ExecuteToolResponse {
    let bytes = tokio::time::timeout(
        CALL_TIMEOUT,
        client.call_unary(
            "exec_tools.ExecToolService",
            "ExecuteTool",
            ExecuteToolRequest {
                session_token: a_caller_token().to_string(),
                session_id: codebase.session_id.clone(),
                tool_name: "Read".to_string(),
                args_json: serde_json::json!({ "path": path }).to_string(),
                daemon_instance_id: codebase.daemon_instance_id.clone(),
                conversation_id: String::new(),
            }
            .encode_to_vec(),
        ),
    )
    .await
    .expect("ExecuteTool in the session room must return within the timeout")
    .expect("ExecuteTool in the session room must succeed");
    ExecuteToolResponse::decode(&bytes[..]).expect("ExecuteToolResponse must decode")
}

// ---------------------------------------------------------------------------
// AC3b — a forwarded read is indistinguishable from a local one
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn a_participant_reads_a_file_held_by_the_codebase_daemon_through_the_facilitating_daemon() {
    // Given a split session, and an agent in the room its facilitating daemon hosts
    let split = SplitSession::start().await;
    let probe = AgentProbe::join(&split, "probe-split-reader").await;

    // When it reads a file that exists only on the codebase daemon's filesystem
    let response = read_file_in_room(
        &probe.rpc_to_facilitating_daemon(),
        &CodebaseTarget::known_to_the_harness(&split.codebase_session_id),
        SEEDED_FILE,
    )
    .await;

    // Then it gets the checkout's contents. The call was addressed to the facilitating daemon, which
    // holds no copy of this file — it forwarded to the codebase daemon and answered as if it had.
    // That is the whole claim of putting the room on the agent's daemon: a participant addresses one
    // identity in one room and never learns where the files are.
    assert!(
        !response.is_error,
        "the forwarded tool call must succeed; error was '{}'",
        response.error_message
    );
    let result: serde_json::Value =
        serde_json::from_str(&response.result_json).expect("result_json must be JSON");
    assert_eq!(result["content"], SEEDED_CONTENTS);
}

// ---------------------------------------------------------------------------
// AC3c — the agent is wired to the identity that is actually in its room
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn the_identity_the_split_agent_is_wired_to_address_is_the_one_in_its_room() {
    // Given a split session, whose agent was launched with the wiring its daemon minted for it
    let split = SplitSession::start().await;
    let wired_identity = split.agent_wiring().await[SERVER_IDENTITY_ENV].clone();

    // When another participant joins the room that same wiring names
    let probe = AgentProbe::join(&split, "probe-wiring-witness").await;

    // Then the identity the agent was told to call is the one that is there. Only the facilitating
    // daemon is: the codebase daemon holds the checkout but hosts no room and joins none, so an
    // agent pointed at it addresses a participant that never arrives — and every tool call it makes
    // waits out its own timeout rather than failing with anything that names the cause.
    assert_eq!(probe.remote_identities(), vec![wired_identity]);
}

#[tokio::test]
#[serial]
async fn a_tool_call_made_as_the_split_agent_is_wired_reads_the_codebase_daemons_file() {
    // Given a split session, and a participant addressing exactly what the agent's wiring names
    let split = SplitSession::start().await;
    let wiring = split.agent_wiring().await;
    let probe = AgentProbe::join(&split, "probe-wired-reader").await;

    // When it reads a file that exists only on the codebase daemon's filesystem
    let response = read_file_in_room(
        &probe.rpc_to(&wiring[SERVER_IDENTITY_ENV]),
        &CodebaseTarget::as_the_agent_was_wired(&wiring),
        SEEDED_FILE,
    )
    .await;

    // Then it gets the checkout's contents. The route the agent was given is the whole claim of a
    // split session — one identity, one room, one session id, and the files on a host it never
    // learns about — so exercising it exactly as wired is the only thing that proves the wiring.
    assert!(
        !response.is_error,
        "the tool call the agent's wiring describes must succeed; error was '{}'",
        response.error_message
    );
    let result: serde_json::Value =
        serde_json::from_str(&response.result_json).expect("result_json must be JSON");
    assert_eq!(result["content"], SEEDED_CONTENTS);
}

// ---------------------------------------------------------------------------
// AC13 — a commit on the codebase daemon is broadcast in the facilitating daemon's room
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn a_commit_on_the_codebase_daemon_is_broadcast_in_the_facilitating_daemons_room() {
    // Given a split session, and an agent watching the room its facilitating daemon hosts
    let split = SplitSession::start().await;
    let mut probe = AgentProbe::join(&split, "probe-split-watcher").await;

    // When a commit lands in the checkout — on the other daemon entirely
    std::fs::write(split.worktree.join("committed.txt"), "work in progress")
        .expect("write into the codebase daemon's worktree");
    git(&split.worktree, &["add", "committed.txt"]);
    git(&split.worktree, &["commit", "-m", "add committed.txt"]);
    let head = head_commit_of(&split.worktree);

    // Then the facilitating daemon announces it in its own room, carrying the new sha. It has no
    // checkout to watch, so the only way it could know is the `GetWorktreeSnapshot` round trip —
    // which makes this the proof that the remote measurement feeds the same events the local one does.
    let event = probe.next_commit().await;
    assert_eq!(event.head_commit, head);
}
