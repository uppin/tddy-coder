//! Acceptance: a daemon with no `github:` block is a whole peer: discoverable, holding its own
//! signing key, serving sessions, and refusing logins its `users.yaml` does not map.
//!
//! Product contract: `docs/ft/daemon/1-WIP/PRD-2026-12-06-optional-github-config.md`.
//!
//! Every daemon under test is built by the real `runtime::build`, because the defect lived in the
//! wiring: with no `github:` block the runtime loaded no key and mounted no session service, while
//! still joining the common room. Two cheap transports, and no LiveKit server:
//!
//! - in process, through `RpcBridge` over the runtime's own roster;
//! - an in-memory `RoomHub` common room, joined through
//!   `RuntimeOptions::with_common_room_connector`, where a peer daemon built by hand discovers the
//!   headless daemon and forwards a session start to it carrying a token the peer signed.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use prost::Message;
use tddy_daemon::common_room_key_directory::advertised_signing_key;
use tddy_daemon::config::DaemonConfig;
use tddy_daemon::runtime::{self, DaemonRuntime, RuntimeOptions};
use tddy_daemon_auth::{load_signing_key, signing_key_path, DaemonSigningKey};
use tddy_daemon_kernel::peer_forwarding::CommonRoom;
use tddy_daemon_livekit::livekit_peer_discovery::CommonRoomPeerRegistry;
use tddy_github::GitHubUser;
use tddy_host_service::multi_host::EligibleDaemonSource;
use tddy_projects::project_storage::{write_projects, ProjectData};
use tddy_room_testkit::{
    HubCommonRoomConnectors, HubEligibleDaemonSource, HubPeerForwarder, RoomHub,
};
use tddy_rpc::{Code, MultiRpcService, RequestMetadata, RequestTransport, RpcBridge, RpcMessage};
use tddy_service::proto::auth::{
    ExchangeCodeRequest, ExchangeCodeResponse, GetAuthUrlRequest, GetAuthUrlResponse,
};
use tddy_service::proto::daemon_config::{
    GetConfigRequest, GetConfigResponse, GetIntegrationStatusRequest, GetIntegrationStatusResponse,
    IntegrationState,
};
use tddy_service::proto::session::{StartSessionRequest, StartSessionResponse};
use tddy_service::proto::token::{GenerateTokenRequest, GenerateTokenResponse};
use tddy_testing_commons::wait::eventually_awaiting;
use tempfile::TempDir;

const THE_MAPPED_LOGIN: &str = "testuser";
const A_LOGIN_NOBODY_MAPPED: &str = "stranger";
const THE_MAPPED_LOGINS_CODE: &str = "testuser-code";
const THE_STRANGERS_CODE: &str = "stranger-code";
const THE_HEADLESS_DAEMON: &str = "headless-pi";
const THE_PEER: &str = "peer-mac";
const THE_COMMON_ROOM: &str = "optional-github-lobby";
const THIS_PROJECT: &str = "019d105b-ac0f-78d3-9a89-409731145a3c";
/// Nothing listens here: a daemon handed the hub connector never dials it.
const AN_UNDIALLED_LIVEKIT_URL: &str = "ws://127.0.0.1:9";
const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(10);

// ---------------------------------------------------------------------------------------------
// The roster, the key and an in-process start

#[tokio::test]
async fn a_daemon_without_a_github_block_mounts_the_session_services_and_no_github_sign_in() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a daemon configured with no `github:` block
    let daemon = a_headless_daemon().await;

    // When its roster is read
    let services = daemon.service_names();

    // Then it serves sessions and hosts, and no GitHub sign-in
    assert!(
        services.contains(&"session.SessionService".to_string())
            && services.contains(&"host.HostService".to_string()),
        "a daemon with no `github:` block mounts its session services; it hosts {services:?}"
    );
    assert!(
        !services.contains(&"auth.AuthService".to_string()),
        "GitHub sign-in needs `github:`; it hosts {services:?}"
    );
    assert!(
        daemon.runtime.session_host.is_some(),
        "a daemon with no `github:` block holds a session host"
    );
}

#[tokio::test]
async fn a_daemon_without_a_github_block_keeps_a_signing_key_of_its_own() {
    // Given a daemon configured with no `github:` block, built once
    let dir = tempfile::tempdir().expect("a temporary directory");
    let config = a_headless_config_in(&dir, None).await;
    let first_boot = build_embedded(config.clone(), None).await;
    let key_path = signing_key_path(&config).expect("the config names a key directory");
    assert!(
        key_path.exists(),
        "the daemon generated its signing key at {}",
        key_path.display()
    );
    let generated = std::fs::read(&key_path).expect("the key file is readable by its owner");
    drop(first_boot);

    // When it is built again from the same data directory
    let _second_boot = build_embedded(config, None).await;

    // Then it signs as the same key: a daemon never regenerates over an identity peers learned
    assert_eq!(
        std::fs::read(&key_path).expect("the key file is still there"),
        generated
    );
}

#[tokio::test]
async fn a_daemon_without_a_github_block_starts_a_workspace_session_for_a_token_its_own_key_signed()
{
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a daemon with no `github:` block, and a token its own key signed for a mapped login —
    // what its local socket and its coding agents' credentials are minted with
    let daemon = a_headless_daemon().await;
    let token = daemon.a_token_of_its_own_for(THE_MAPPED_LOGIN);

    // When a workspace session is started in process with that token
    let started: StartSessionResponse = daemon
        .call(
            "session.SessionService",
            "StartSession",
            a_workspace_start(&token),
        )
        .await
        .unwrap_or_else(|status| panic!("the workspace session starts: {status}"));

    // Then the session exists
    assert!(
        !started.session_id.is_empty(),
        "a started session has an id: {started:?}"
    );
}

#[tokio::test]
async fn a_daemon_without_a_github_block_reports_github_sign_in_disabled() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a daemon with no `github:` block, and a mapped login's token its own key signed
    let daemon = a_headless_daemon().await;
    let token = daemon.a_token_of_its_own_for(THE_MAPPED_LOGIN);

    // When its integration status is read
    let status: GetIntegrationStatusResponse = daemon
        .call(
            "daemon_config.DaemonConfigService",
            "GetIntegrationStatus",
            GetIntegrationStatusRequest {
                session_token: token,
            },
        )
        .await
        .unwrap_or_else(|status| panic!("a mapped login reads the integration status: {status}"));

    // Then GitHub sign-in is listed as switched off
    let github = status
        .integrations
        .iter()
        .find(|integration| integration.id == "github")
        .unwrap_or_else(|| panic!("the board has a GitHub sign-in entry: {status:?}"));
    assert_eq!(github.state, IntegrationState::Disabled as i32);
}

// ---------------------------------------------------------------------------------------------
// Discovery and a forwarded start, over the in-memory common room

#[tokio::test]
async fn a_daemon_without_a_github_block_is_listed_as_eligible_by_a_peer_in_its_common_room() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a peer daemon in the common room, and a daemon with no `github:` block joining it
    let room = AnInMemoryCommonRoom::new();
    let peer = room.a_peer_daemon();
    let _headless = room.a_headless_daemon_in_it().await;

    // When the peer lists the daemons it can route to
    let listed = peer.waits_until_it_lists(THE_HEADLESS_DAEMON).await;

    // Then the headless daemon is one of them
    assert!(listed, "the peer lists {THE_HEADLESS_DAEMON} as eligible");
}

#[tokio::test]
async fn a_peer_forwards_a_session_start_to_a_daemon_without_a_github_block() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a headless daemon the peer has discovered
    let room = AnInMemoryCommonRoom::new();
    let peer = room.a_peer_daemon();
    let _headless = room.a_headless_daemon_in_it().await;
    peer.waits_until_it_lists(THE_HEADLESS_DAEMON).await;

    // When the peer forwards a workspace start carrying a token it signed for a login the
    // headless daemon's `users.yaml` maps
    let token = peer.a_token_for(THE_MAPPED_LOGIN);
    let started = peer
        .forwards_a_workspace_start_to(THE_HEADLESS_DAEMON, &token)
        .await
        .unwrap_or_else(|status| panic!("the forwarded start succeeds: {status}"));

    // Then the session started on the headless daemon
    assert!(
        !started.session_id.is_empty(),
        "a started session has an id: {started:?}"
    );
}

#[tokio::test]
async fn a_daemon_without_a_github_block_refuses_a_forwarded_login_its_users_file_does_not_map() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a headless daemon the peer has discovered
    let room = AnInMemoryCommonRoom::new();
    let peer = room.a_peer_daemon();
    let _headless = room.a_headless_daemon_in_it().await;
    peer.waits_until_it_lists(THE_HEADLESS_DAEMON).await;

    // When the peer forwards a start for a login the headless daemon's `users.yaml` does not map
    let token = peer.a_token_for(A_LOGIN_NOBODY_MAPPED);
    let refused = peer
        .forwards_a_workspace_start_to(THE_HEADLESS_DAEMON, &token)
        .await
        .expect_err("an unmapped login is refused");

    // Then it is refused as not mapped, with no default OS user to fall back on
    assert_eq!(refused.code, Code::PermissionDenied, "{refused}");
}

// ---------------------------------------------------------------------------------------------
// The settings and room-token gates, on a daemon that does sign in with GitHub

#[tokio::test]
async fn the_settings_service_refuses_a_verified_login_the_users_file_does_not_map() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a daemon with GitHub sign-in, and a login GitHub vouched for that no row maps
    let daemon = a_signing_in_daemon().await;
    let token = daemon.a_stub_login(THE_STRANGERS_CODE).await;

    // When that login reads the daemon's settings
    let refused = daemon
        .call::<_, GetConfigResponse>(
            "daemon_config.DaemonConfigService",
            "GetConfig",
            GetConfigRequest {
                session_token: token,
            },
        )
        .await
        .expect_err("an unmapped login may not read the daemon's settings");

    // Then it is refused
    assert!(
        matches!(refused.code, Code::Unauthenticated | Code::PermissionDenied),
        "{refused}"
    );
}

#[tokio::test]
async fn the_room_token_mint_refuses_a_verified_login_the_users_file_does_not_map() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a daemon with GitHub sign-in, and a login GitHub vouched for that no row maps
    let daemon = a_signing_in_daemon().await;
    let token = daemon.a_stub_login(THE_STRANGERS_CODE).await;

    // When that login asks for a room JWT
    let refused = daemon
        .call::<_, GenerateTokenResponse>(
            "token.TokenService",
            "GenerateToken",
            GenerateTokenRequest {
                room: THE_COMMON_ROOM.to_string(),
                identity: "web-stranger".to_string(),
                session_token: token,
            },
        )
        .await
        .expect_err("an unmapped login may not mint a room JWT");

    // Then it is refused
    assert!(
        matches!(refused.code, Code::Unauthenticated | Code::PermissionDenied),
        "{refused}"
    );
}

#[tokio::test]
async fn a_daemon_with_a_github_block_still_serves_github_sign_in() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a daemon with GitHub sign-in, and its mapped login signed in
    let daemon = a_signing_in_daemon().await;
    let token = daemon.a_stub_login(THE_MAPPED_LOGINS_CODE).await;

    // When its roster and integration status are read
    let services = daemon.service_names();
    let status: GetIntegrationStatusResponse = daemon
        .call(
            "daemon_config.DaemonConfigService",
            "GetIntegrationStatus",
            GetIntegrationStatusRequest {
                session_token: token,
            },
        )
        .await
        .unwrap_or_else(|status| panic!("a mapped login reads the integration status: {status}"));

    // Then GitHub sign-in is served and reported as up
    assert!(
        services.contains(&"auth.AuthService".to_string()),
        "a `github:` block registers GitHub sign-in; it hosts {services:?}"
    );
    let github = status
        .integrations
        .iter()
        .find(|integration| integration.id == "github")
        .unwrap_or_else(|| panic!("the board has a GitHub sign-in entry: {status:?}"));
    assert_eq!(github.state, IntegrationState::Connected as i32);
}

// ---------------------------------------------------------------------------------------------
// The daemons under test

/// A daemon built by `runtime::build`, its roster reachable in process.
struct ABuiltDaemon {
    runtime: DaemonRuntime,
    rpc: RpcBridge<MultiRpcService>,
    config: DaemonConfig,
    _dir: TempDir,
    _repo: TempDir,
}

/// A daemon with no `github:` block, a `users.yaml` row for [`THE_MAPPED_LOGIN`] and a project.
async fn a_headless_daemon() -> ABuiltDaemon {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let repo = a_repo_with_origin();
    register_the_project(&dir, &repo);
    let config = a_headless_config_in(&dir, None).await;
    let runtime = build_embedded(config.clone(), Some(&dir)).await;
    ABuiltDaemon::over(runtime, config, dir, repo)
}

/// A daemon with stub GitHub sign-in knowing both logins, only one of them mapped.
async fn a_signing_in_daemon() -> ABuiltDaemon {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let repo = a_repo_with_origin();
    let yaml = format!(
        "listen:\n  web_port: {port}\n  web_host: 127.0.0.1\n\
         tddy_data_dir: \"{data_dir}\"\n\
         github:\n  stub: true\n  stub_codes: \"{THE_MAPPED_LOGINS_CODE}:{THE_MAPPED_LOGIN},{THE_STRANGERS_CODE}:{A_LOGIN_NOBODY_MAPPED}\"\n\
         users:\n  - github_user: {THE_MAPPED_LOGIN}\n    os_user: {os_user}\n\
         livekit:\n  enabled: true\n  url: {AN_UNDIALLED_LIVEKIT_URL}\n  api_key: devkey\n  api_secret: secret\n",
        port = a_free_tcp_port().await,
        data_dir = dir.path().join("tddy").display(),
        os_user = the_os_user_this_process_runs_as(),
    );
    let config: DaemonConfig = serde_yaml::from_str(&yaml).expect("the config fixture parses");
    let runtime = build_embedded(config.clone(), Some(&dir)).await;
    ABuiltDaemon::over(runtime, config, dir, repo)
}

impl ABuiltDaemon {
    fn over(runtime: DaemonRuntime, config: DaemonConfig, dir: TempDir, repo: TempDir) -> Self {
        let rpc = RpcBridge::new(MultiRpcService::new(
            tddy_daemon_livekit::common_room_supervisor::cloned_entries(&runtime.entries),
        ));
        Self {
            runtime,
            rpc,
            config,
            _dir: dir,
            _repo: repo,
        }
    }

    fn service_names(&self) -> Vec<String> {
        self.runtime
            .service_names()
            .into_iter()
            .map(str::to_string)
            .collect()
    }

    /// An access token for `login`, signed by the key this daemon keeps in its data directory.
    fn a_token_of_its_own_for(&self, login: &str) -> String {
        load_signing_key(&self.config)
            .expect("the daemon's signing key is loadable")
            .signer()
            .mint_access(&a_github_user(login))
    }

    /// Sign in through the stub's redirect flow with `code`; returns the session token.
    async fn a_stub_login(&self, code: &str) -> String {
        let url: GetAuthUrlResponse = self
            .call("auth.AuthService", "GetAuthUrl", GetAuthUrlRequest {})
            .await
            .expect("an authorize url is handed out");
        let exchanged: ExchangeCodeResponse = self
            .call(
                "auth.AuthService",
                "ExchangeCode",
                ExchangeCodeRequest {
                    code: code.to_string(),
                    state: url.state,
                },
            )
            .await
            .expect("the stub completes the login");
        exchanged.session_token
    }

    async fn call<Req: Message, Res: Message + Default>(
        &self,
        service: &str,
        method: &str,
        request: Req,
    ) -> Result<Res, tddy_rpc::Status> {
        let message = RpcMessage::new(
            request.encode_to_vec(),
            RequestMetadata::over(RequestTransport::InProcess),
        );
        let wire_bytes = match self
            .rpc
            .handle_messages(service, method, &[message])
            .await?
        {
            tddy_rpc::ResponseBody::Complete(mut chunks) => chunks.remove(0),
            _ => panic!("{service}/{method} is unary"),
        };
        Ok(Res::decode(&wire_bytes[..]).expect("a unary response decodes"))
    }
}

/// One in-memory common room, shared by a hand-built peer and the daemons joining it.
struct AnInMemoryCommonRoom {
    hub: RoomHub,
}

/// The headless daemon joined to the room, with its tasks running.
struct AHeadlessDaemonInTheRoom {
    tasks: runtime::RuntimeTaskHandles,
    _dir: TempDir,
    _repo: TempDir,
}

impl Drop for AHeadlessDaemonInTheRoom {
    fn drop(&mut self) {
        self.tasks.abort_all();
    }
}

/// A peer daemon in the room: its own key advertised, its registry synced, routing through the
/// hub the way the kernel's `CommonRoom` routes through LiveKit.
struct APeerDaemon {
    key: DaemonSigningKey,
    eligible: Arc<HubEligibleDaemonSource>,
    common_room: CommonRoom,
    _advertisement: tddy_room_testkit::HubParticipant,
    _registry_sync: tokio::task::JoinHandle<()>,
    _dir: TempDir,
}

impl AnInMemoryCommonRoom {
    fn new() -> Self {
        Self {
            hub: RoomHub::new(),
        }
    }

    fn a_peer_daemon(&self) -> APeerDaemon {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let key = DaemonSigningKey::load_or_generate(&dir.path().join("signing_key.pem"))
            .expect("the peer generates its keypair");
        let config: Arc<DaemonConfig> = Arc::new(
            serde_yaml::from_str(&format!(
                "daemon_instance_id: {THE_PEER}\nlisten:\n  web_port: 1\n"
            ))
            .expect("the peer's config parses"),
        );
        let advertisement =
            self.hub
                .advertise_daemon(THE_COMMON_ROOM, &config, &advertised_signing_key(&key));
        let registry = Arc::new(CommonRoomPeerRegistry::new());
        let registry_sync =
            self.hub
                .attach_registry(THE_COMMON_ROOM, THE_PEER, Arc::clone(&registry));
        let common_room = CommonRoom::new(
            HubPeerForwarder::new(
                self.hub.clone(),
                THE_COMMON_ROOM,
                format!("daemon-{THE_PEER}"),
            ),
            &config,
        );
        let eligible = HubEligibleDaemonSource::new(config, registry, common_room.clone());
        APeerDaemon {
            key,
            eligible,
            common_room,
            _advertisement: advertisement,
            _registry_sync: registry_sync,
            _dir: dir,
        }
    }

    async fn a_headless_daemon_in_it(&self) -> AHeadlessDaemonInTheRoom {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let repo = a_repo_with_origin();
        register_the_project(&dir, &repo);
        let config = a_headless_config_in(&dir, Some(THE_COMMON_ROOM)).await;
        let options = RuntimeOptions::for_embedded(
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        )
        .with_config_path(Some(dir.path().join("daemon.yaml")))
        .with_common_room_connector(HubCommonRoomConnectors::new(self.hub.clone()));
        let runtime = runtime::build(config, options)
            .await
            .expect("the headless daemon builds");
        AHeadlessDaemonInTheRoom {
            tasks: runtime.tasks.spawn(),
            _dir: dir,
            _repo: repo,
        }
    }
}

impl APeerDaemon {
    /// Whether `instance_id` appears among the daemons this peer can route to, within the
    /// discovery timeout. Panics naming what it saw when it never does.
    async fn waits_until_it_lists(&self, instance_id: &str) -> bool {
        eventually_awaiting(
            &format!("the peer lists {instance_id}"),
            DISCOVERY_TIMEOUT,
            || {
                let listed: Vec<String> = self
                    .eligible
                    .list_eligible_daemons()
                    .into_iter()
                    .map(|daemon| daemon.instance_id.0)
                    .collect();
                std::future::ready(if listed.iter().any(|id| id == instance_id) {
                    Ok(true)
                } else {
                    Err(format!("the peer lists {listed:?}"))
                })
            },
        )
        .await
    }

    /// An access token for `login`, signed by this peer's key — what a browser signed in on the
    /// peer holds, and what the peer forwards.
    fn a_token_for(&self, login: &str) -> String {
        self.key.signer().mint_access(&a_github_user(login))
    }

    async fn forwards_a_workspace_start_to(
        &self,
        instance_id: &str,
        token: &str,
    ) -> Result<StartSessionResponse, tddy_rpc::Status> {
        let answer = self
            .common_room
            .forward_to_peer(
                instance_id,
                "session.SessionService",
                "StartSession",
                a_workspace_start(token).encode_to_vec(),
            )
            .await?;
        Ok(StartSessionResponse::decode(&answer[..]).expect("a start response decodes"))
    }
}

// ---------------------------------------------------------------------------------------------
// Fixtures

/// No `github:` block. A `users:` row for [`THE_MAPPED_LOGIN`] only, and a common room when
/// `room` names one.
async fn a_headless_config_in(dir: &TempDir, room: Option<&str>) -> DaemonConfig {
    let livekit = room
        .map(|room| {
            format!(
                "livekit:\n  enabled: true\n  url: {AN_UNDIALLED_LIVEKIT_URL}\n  api_key: devkey\n  api_secret: secret\n  common_room: {room}\n"
            )
        })
        .unwrap_or_default();
    let yaml = format!(
        "daemon_instance_id: {THE_HEADLESS_DAEMON}\n\
         listen:\n  web_port: {port}\n  web_host: 127.0.0.1\n\
         tddy_data_dir: \"{data_dir}\"\n\
         users:\n  - github_user: {THE_MAPPED_LOGIN}\n    os_user: {os_user}\n\
         {livekit}",
        port = a_free_tcp_port().await,
        data_dir = dir.path().join("tddy").display(),
        os_user = the_os_user_this_process_runs_as(),
    );
    serde_yaml::from_str(&yaml).expect("the config fixture parses")
}

async fn build_embedded(config: DaemonConfig, dir: Option<&TempDir>) -> DaemonRuntime {
    runtime::build(
        config,
        RuntimeOptions::for_embedded(
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        )
        .with_config_path(dir.map(|dir| dir.path().join("daemon.yaml"))),
    )
    .await
    .expect("the daemon runtime builds")
}

fn a_workspace_start(token: &str) -> StartSessionRequest {
    StartSessionRequest {
        session_token: token.to_string(),
        project_id: THIS_PROJECT.to_string(),
        session_type: "workspace".to_string(),
        ..Default::default()
    }
}

fn a_github_user(login: &str) -> GitHubUser {
    GitHubUser {
        id: 0,
        login: login.to_string(),
        avatar_url: String::new(),
        name: login.to_string(),
    }
}

fn register_the_project(dir: &TempDir, repo: &TempDir) {
    write_projects(
        &dir.path().join("tddy").join("projects"),
        &[ProjectData {
            project_id: THIS_PROJECT.to_string(),
            name: THIS_PROJECT.to_string(),
            git_url: String::new(),
            main_repo_path: repo.path().display().to_string(),
            main_branch_ref: Some("origin/main".to_string()),
            remote_name: None,
            host_repo_paths: Default::default(),
            accounts: Vec::new(),
            local_gh: false,
            home_session_id: None,
            orchestrator_defaults: None,
            lifecycle: Default::default(),
        }],
    )
    .expect("the project is registered");
}

/// A git repository with an `origin` it has pushed `main` to, so a worktree can be cut from it.
fn a_repo_with_origin() -> TempDir {
    let repo = tempfile::tempdir().expect("a temporary repository");
    let git = |args: &[&str]| run_git(repo.path(), args);
    git(&["init", "-q", "-b", "main"]);
    git(&["config", "user.name", "Test"]);
    git(&["config", "user.email", "t@t.com"]);
    git(&["commit", "-q", "--allow-empty", "-m", "init"]);
    git(&["remote", "add", "origin", repo.path().to_str().unwrap()]);
    git(&["push", "-q", "-u", "origin", "main"]);
    repo
}

fn run_git(dir: &Path, args: &[&str]) {
    let status = tddy_workspace_bins::git_stub::command()
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "t@t.com")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "t@t.com")
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?} succeeds");
}

fn the_os_user_this_process_runs_as() -> String {
    // SAFETY: `getuid` has no preconditions and cannot fail.
    tddy_session_lifecycle::user_sessions_path::username_for_uid(unsafe { libc::getuid() })
        .expect("the test process runs as a named user")
}

/// A port that is free at this moment, so nothing in the fixture competes for a fixed one.
async fn a_free_tcp_port() -> u16 {
    tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("no loopback port was available")
        .local_addr()
        .expect("the bound listener has no address")
        .port()
}
