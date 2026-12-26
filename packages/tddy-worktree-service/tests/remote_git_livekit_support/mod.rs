//! The served-project fixture shared by `remote_git_livekit_acceptance.rs` and the real-git interop
//! set (`real_git_interop.rs`): a daemon project used as a git remote over a real LiveKit server,
//! with the real `auth.LiveKitTokenService` minting the room token over a real Connect-HTTP server.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_daemon_auth::SessionTokens;
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_livekit::{LiveKitParticipant, RoomOptions};
use tddy_livekit_testkit::LiveKitTestkit;
use tddy_projects::project_storage::{write_projects_on, ProjectData};
use tddy_service::RemoteGitServiceServer;
use tddy_worktree_service::remote_git_service::{
    PackSpawner, ProjectsDirResolver, RemoteGitServiceImpl, UserResolver,
};

pub const GITHUB_USER: &str = "testuser";
pub const PROJECT_NAME: &str = "my-app";
pub const PROJECT_ID: &str = "0198f1b0-0000-7000-8000-00000000e2e0";
/// LiveKit's API secret — a room credential, never given to the client: with it a client could
/// mint itself into any room as anybody. Session tokens are signed with the daemon's own key.
pub const LK_API_SECRET: &str = "secret";

/// The OS user the daemon serves the project as. Unlike the admission suite — which stops before
/// anything is spawned and can name any string — this suite runs a real `git` child, so the account
/// has to exist: `git_argv` resolves it through passwd to drop privilege to it.
pub fn serving_os_user() -> String {
    std::env::var("USER").expect("USER must be set")
}

/// A repository on the daemon side, plus the client-side environment git needs to reach it.
pub struct AServedProject {
    /// The daemon's checkout — the origin git talks to.
    pub repo_path: PathBuf,
    /// Where clones are made.
    pub workspace: PathBuf,
    /// The daemon this project is served by; the host half of every remote URL.
    pub daemon_instance_id: String,
    /// The daemon's Connect-HTTP root — the only address the client is given.
    pub daemon_url: String,
    pub ssh_command: String,
    /// The daemon's signing identity — what the credentials a developer configures are signed with.
    pub tokens: SessionTokens,
    pub _daemon: BackgroundTask,
    pub _daemon_http: BackgroundTask,
    pub _testkit: LiveKitTestkit,
    pub _home: tempfile::TempDir,
    pub _config_dir: tempfile::TempDir,
}

impl AServedProject {
    pub fn remote_url(&self) -> String {
        format!("{}:{PROJECT_NAME}", self.daemon_instance_id)
    }

    /// A `GIT_SSH_COMMAND` for this daemon carrying `credential` instead of the fixture's default
    /// access token — e.g. `--refresh-token …`.
    pub fn ssh_command_with(&self, credential: &str) -> String {
        format!(
            "{} --daemon-url {} {credential}",
            remote_git_repo_binary().display(),
            self.daemon_url
        )
    }
}

/// A server that lives exactly as long as the fixture that started it.
pub struct BackgroundTask(tokio::task::JoinHandle<()>);

impl Drop for BackgroundTask {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// `git` with a deterministic identity and this feature's transport wired in.
///
/// `GIT_SSH_VARIANT` decides which argv shape git produces: `simple` passes `<host> <command>`,
/// `ssh` also passes options ahead of the host. Both must resolve — see AC3.
pub fn git_using(
    project: &AServedProject,
    variant: &str,
    cwd: &Path,
    args: &[&str],
) -> std::process::Output {
    tddy_workspace_bins::git_stub::command()
        .args(args)
        .current_dir(cwd)
        .env("GIT_SSH_COMMAND", &project.ssh_command)
        .env("GIT_SSH_VARIANT", variant)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_AUTHOR_NAME", "Acceptance")
        .env("GIT_AUTHOR_EMAIL", "acceptance@example.invalid")
        .env("GIT_COMMITTER_NAME", "Acceptance")
        .env("GIT_COMMITTER_EMAIL", "acceptance@example.invalid")
        .output()
        .expect("git must run")
}

pub fn git(project: &AServedProject, cwd: &Path, args: &[&str]) -> std::process::Output {
    git_using(project, "simple", cwd, args)
}

pub fn git_ok(project: &AServedProject, cwd: &Path, args: &[&str]) -> String {
    assert_git_succeeded(&git(project, cwd, args), args)
}

pub fn assert_git_succeeded(output: &std::process::Output, args: &[&str]) -> String {
    assert!(
        output.status.success(),
        "git {args:?} failed ({}):\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

/// Plain `git` with no transport wiring — for setting up and inspecting the origin.
pub fn local_git(cwd: &Path, args: &[&str]) -> String {
    let output = tddy_workspace_bins::git_stub::command()
        .args(args)
        .current_dir(cwd)
        .env("GIT_AUTHOR_NAME", "Acceptance")
        .env("GIT_AUTHOR_EMAIL", "acceptance@example.invalid")
        .env("GIT_COMMITTER_NAME", "Acceptance")
        .env("GIT_COMMITTER_EMAIL", "acceptance@example.invalid")
        .output()
        .expect("git must run");
    assert!(
        output.status.success(),
        "git {args:?} failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

/// The client binary, built into the same target directory as this test.
pub fn remote_git_repo_binary() -> PathBuf {
    let mut dir = std::env::current_exe().expect("test executable path");
    dir.pop(); // deps/
    if dir.ends_with("deps") {
        dir.pop();
    }
    let binary = dir.join("tddy-remote-git-repo");
    assert!(
        binary.exists(),
        "tddy-remote-git-repo is not built at {}; build it before running this suite",
        binary.display()
    );
    binary
}

/// A repository containing a text file and a binary file — the binary one is what proves the pack
/// survived, since any newline translation or dropped byte changes its hash.
pub fn seed_repository(repo_path: &Path) {
    std::fs::create_dir_all(repo_path).expect("create repo dir");
    local_git(repo_path, &["init", "--initial-branch=main"]);
    std::fs::write(repo_path.join("README.md"), "line one\nline two\n").expect("write README");
    let binary_content: Vec<u8> = (0..=255u8).cycle().take(64 * 1024).collect();
    std::fs::write(repo_path.join("payload.bin"), &binary_content).expect("write payload");
    local_git(repo_path, &["add", "."]);
    local_git(repo_path, &["commit", "-m", "seed"]);
}

pub fn a_github_user(login: &str) -> tddy_github::GitHubUser {
    tddy_github::GitHubUser {
        id: 1,
        login: login.to_string(),
        avatar_url: String::new(),
        name: login.to_string(),
    }
}

/// An access token of the kind the web UI hands out, signed with the daemon's own key.
pub fn an_access_token_for(tokens: &SessionTokens, login: &str) -> String {
    tokens.signer().mint_access(&a_github_user(login))
}

/// The 7-day credential a developer configures once.
pub fn a_refresh_token_for(tokens: &SessionTokens, login: &str) -> String {
    tokens.signer().mint_refresh(&a_github_user(login))
}

/// Stand up everything a `git clone` needs: a seeded repository, the daemon's LiveKit participant
/// serving `RemoteGitService`, and the daemon's Connect-HTTP surface serving `auth.AuthService` and
/// `auth.LiveKitTokenService`.
///
/// `suffix` names this test's own room and daemon instance, so one test's participants cannot be
/// mistaken for another's.
pub async fn a_served_project(suffix: &str) -> AServedProject {
    a_served_project_inner(suffix, None).await
}

/// [`a_served_project`], with `spawner` answering admitted pack verbs instead of spawning host
/// `git-upload-pack` / `git-receive-pack`.
pub async fn a_served_project_with_pack_spawner(
    suffix: &str,
    spawner: Arc<dyn PackSpawner>,
) -> AServedProject {
    a_served_project_inner(suffix, Some(spawner)).await
}

async fn a_served_project_inner(
    suffix: &str,
    pack_spawner: Option<Arc<dyn PackSpawner>>,
) -> AServedProject {
    let testkit = LiveKitTestkit::start()
        .await
        .expect("LiveKit testkit must start");
    let ws_url = testkit.get_ws_url();
    let room = format!("tddy-remote-git-{suffix}");
    let daemon_instance_id = format!("acceptance-daemon-{suffix}");

    let home = tempfile::tempdir().expect("tempdir");
    let repo_path = home.path().join("repos").join(PROJECT_NAME);
    seed_repository(&repo_path);

    let projects_dir = home.path().join(".tddy").join("projects");
    write_projects_on(
        &tddy_fs_testing::DiskFs,
        &projects_dir,
        &[ProjectData {
            project_id: PROJECT_ID.to_string(),
            name: PROJECT_NAME.to_string(),
            git_url: "https://github.com/example/my-app.git".to_string(),
            main_repo_path: repo_path.to_string_lossy().to_string(),
            main_branch_ref: None,
            remote_name: None,
            host_repo_paths: Default::default(),
            accounts: Vec::new(),
            local_gh: false,
            home_session_id: None,
            orchestrator_defaults: None,
            lifecycle: Default::default(),
        }],
    )
    .expect("write projects.yaml");

    // The same config the daemon would load: one mapped user, stub GitHub, an `auth_storage` its
    // signing key lives in, and a LiveKit block for the room.
    let config_dir = tempfile::tempdir().expect("tempdir");
    let config_path = config_dir.path().join("daemon.yaml");
    std::fs::write(
        &config_path,
        format!(
            "\
             github:\n  stub: true\n\
             auth_storage: \"{}\"\n\
             livekit:\n  enabled: true\n  url: \"{ws_url}\"\n  api_key: \"devkey\"\n  \
             api_secret: \"{LK_API_SECRET}\"\n  common_room: \"{room}\"\n",
            config_dir.path().join("auth").display()
        ),
    )
    .expect("write daemon.yaml");
    std::fs::write(
        std::path::Path::new(&(config_path))
            .parent()
            .expect("a config directory")
            .join("users.yaml"),
        format!(
            "- github_user: \"{GITHUB_USER}\"\n  os_user: \"{}\"\n",
            serving_os_user()
        ),
    )
    .unwrap();
    let config =
        DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &config_path).expect("config must parse");

    // The daemon's own surfaces, composed the way `runtime::build` composes them: the session
    // identity (whose `auth.LiveKitTokenService` is the mint the git transport calls), GitHub
    // sign-in over it, and one resolver both they and `RemoteGitService` verify tokens with.
    let session = tddy_daemon_auth::build_session_identity(
        &config,
        Arc::new(tddy_daemon_auth::StandaloneKeyDirectory),
        tddy_daemon_livekit::room_tokens::room_token_minter(config.livekit.as_ref()),
        &tddy_fs_testing::DiskFs,
    )
    .expect("the session identity builds");
    let auth = tddy_daemon_auth::auth::build_auth_entries(
        &config,
        "127.0.0.1",
        0,
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
    )
    .expect("auth must build");
    let user_resolver: UserResolver = session.user_resolver.clone();
    let tokens = session.tokens.clone();

    let mut roster = session.entries;
    roster.extend(auth.entries);

    let daemon_http_router = tddy_connectrpc::connect_router(tddy_rpc::RpcBridge::new(
        tddy_rpc::MultiRpcService::new(roster),
    ));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind the daemon's HTTP surface");
    let daemon_url = format!("http://{}", listener.local_addr().expect("local addr"));
    let daemon_http = BackgroundTask(tokio::spawn(async move {
        let _ = axum::serve(listener, daemon_http_router).await;
    }));

    let resolver_dir = projects_dir.clone();
    let projects_dir_resolver: ProjectsDirResolver =
        Arc::new(move |os_user| (os_user == serving_os_user()).then(|| resolver_dir.clone()));

    let mut remote_git = RemoteGitServiceImpl::new(
        tddy_workspace_bins::git_stub::git_program(),
        user_resolver,
        projects_dir_resolver,
        Arc::new(config),
        tddy_fs_testing::disk_fs(),
    );
    if let Some(spawner) = pack_spawner {
        remote_git = remote_git.with_pack_spawner(spawner);
    }
    let service = RemoteGitServiceServer::new(remote_git);
    let daemon_token = testkit
        .generate_token(&room, &format!("daemon-{daemon_instance_id}"))
        .expect("daemon token");
    let participant = LiveKitParticipant::connect(
        &ws_url,
        &daemon_token,
        service,
        RoomOptions::default(),
        None,
        None,
    )
    .await
    .expect("the daemon participant must join");
    let daemon = BackgroundTask(tokio::spawn(async move {
        let _ = participant.run().await;
    }));

    let workspace = home.path().join("workspace");
    std::fs::create_dir_all(&workspace).expect("create workspace");

    let ssh_command = format!(
        "{} --daemon-url {daemon_url} --session-token {}",
        remote_git_repo_binary().display(),
        an_access_token_for(&tokens, GITHUB_USER)
    );

    AServedProject {
        repo_path,
        workspace,
        daemon_instance_id,
        daemon_url,
        ssh_command,
        tokens,
        _daemon: daemon,
        _daemon_http: daemon_http,
        _testkit: testkit,
        _home: home,
        _config_dir: config_dir,
    }
}

// --- AC20: clone ------------------------------------------------------------------------------
