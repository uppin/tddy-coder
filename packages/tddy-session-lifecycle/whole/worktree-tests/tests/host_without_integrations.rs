//! A session host built with nothing wired — every extension port at its null object — still
//! serves a local session end to end (`docs/ft/daemon/session-room.md` § Configuration):
//! the daemon's wiring may leave the LiveKit plugin out, and what is left is a working daemon.
//! Worktree operations are not an integration: a daemon always installs them.

#[path = "real_worktrees/mod.rs"]
mod real_worktrees;

use real_worktrees::with_real_worktrees;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_rpc::{Request, RequestMetadata, RequestTransport};
use tddy_service::proto::session::{
    ConnectSessionRequest, ConnectSessionResponse, DeleteSessionRequest, ResumeSessionRequest,
    SessionService as SessionServiceTrait, StartSessionRequest,
};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_session_lifecycle::peer_routing::PeerRouting;
use tddy_session_lifecycle::test_util::TEST_TOKEN;
use tddy_testing_commons::stub_scripts::a_stub_agent_script;
use tddy_testing_commons::wait::eventually_awaiting;

const PROJECT_ID: &str = "host-without-integrations";
/// A safety net for the stub agent's terminal to be seen gone, not a prediction of how long it
/// takes.
const OBSERVE: Duration = Duration::from_secs(20);

fn os_user() -> String {
    std::env::var("USER").expect("USER must be set to resolve the session's OS user")
}

/// Runs `git` in `dir` with a fixed identity, so a machine with no git config still commits.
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

/// A repository whose `origin` is itself, so the worktree setup's fetch needs no server.
fn a_repository_with_origin(dir: &Path) {
    git(dir, &["init", "-b", "main"]);
    git(dir, &["commit", "--allow-empty", "-m", "seed"]);
    git(dir, &["remote", "add", "origin", dir.to_str().unwrap()]);
    git(dir, &["push", "-u", "origin", "main"]);
}

/// A daemon host constructed and given nothing else: no room integration, no reach, no terminal
/// exposure, no peers.
struct AHostWithNothingWired {
    host: DaemonSessionHost,
    manager: Arc<CliSessionManager>,
    sessions_base: PathBuf,
    _sessions: tempfile::TempDir,
    _repo: tempfile::TempDir,
    _stubs: tempfile::TempDir,
    _config: tempfile::TempDir,
}

fn a_host_with_nothing_wired() -> AHostWithNothingWired {
    let repo = tempfile::tempdir().unwrap();
    a_repository_with_origin(repo.path());
    let stubs = tempfile::tempdir().unwrap();
    let claude = a_stub_agent_script(stubs.path(), "stub-claude.sh")
        .echoing_argv()
        .build();

    let config_dir = tempfile::tempdir().unwrap();
    let config_path = config_dir.path().join("daemon.yaml");
    let user = os_user();
    std::fs::write(
        &config_path,
        "allowed_tools:\n  - path: /bin/true\n    label: true\n",
    )
    .unwrap();
    std::fs::write(
        std::path::Path::new(&(config_path))
            .parent()
            .expect("a config directory")
            .join("users.yaml"),
        format!("- github_user: \"{user}\"\n  os_user: \"{user}\"\n"),
    )
    .unwrap();
    let config = tddy_session_lifecycle::config::DaemonConfig::load_on(
        &tddy_fs_testing::DiskFs,
        &config_path,
    )
    .expect("daemon.yaml must load");

    let sessions = tempfile::tempdir().unwrap();
    let projects_dir = sessions.path().join("projects");
    std::fs::create_dir_all(&projects_dir).unwrap();
    std::fs::write(
        projects_dir.join("projects.yaml"),
        format!(
            "projects:\n  - project_id: {PROJECT_ID}\n    name: {PROJECT_ID}\n    git_url: \"\"\n    main_repo_path: {}\n",
            repo.path().display()
        ),
    )
    .unwrap();
    let base = sessions.path().to_path_buf();
    let manager = Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs()));
    let host = DaemonSessionHost::new(
        tddy_fs_testing::disk_fs(),
        config.clone(),
        Arc::new(move |_| Some(base.clone())),
        sessions.path().to_path_buf(),
        Arc::new(move |token| (token == TEST_TOKEN).then(|| user.clone())),
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        PeerRouting::local_only(&config),
        Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
        Arc::clone(&manager),
        tddy_session_lifecycle::test_util::coding_agents_with_binaries(
            &tddy_fs_testing::disk_fs(),
            tddy_actions_testing::a_tool_host_with_envs_on(tddy_fs_testing::disk_fs()),
            &[("claude", claude.as_path())],
        ),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ));
    let host = with_real_worktrees(host);
    AHostWithNothingWired {
        host,
        manager,
        sessions_base: sessions.path().to_path_buf(),
        _sessions: sessions,
        _repo: repo,
        _stubs: stubs,
        _config: config_dir,
    }
}

impl AHostWithNothingWired {
    /// Wait for `session_id`'s agent to have ended: its terminal gone and its exit hook finished.
    /// A resume of a session whose agent is still running is refused.
    async fn agent_has_ended(&self, session_id: &str) {
        eventually_awaiting(
            &format!("session {session_id}'s agent to end"),
            OBSERVE,
            || async {
                match self.manager.get(session_id).await {
                    None => Ok(()),
                    Some(_) => Err("its terminal is still registered".to_string()),
                }
            },
        )
        .await;
        self.manager.exit_hook_settled(session_id).await;
    }
}

#[tokio::test]
async fn a_host_built_with_nothing_wired_serves_a_local_session() {
    // Given a host with every extension port at its null object
    let daemon = a_host_with_nothing_wired();

    // When a session is started on it
    let started = daemon
        .host
        .start_session(Request::direct(StartSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            project_id: PROJECT_ID.to_string(),
            session_type: "claude-cli".to_string(),
            model: "claude-opus-5".to_string(),
            ..Default::default()
        }))
        .await
        .expect("a session starts with no integration wired")
        .into_inner();
    let session_dir = unified_session_dir_path(&daemon.sessions_base, &started.session_id);

    // Then it has no room, and connecting from this host attaches without one
    assert_eq!(started.livekit_room, "");
    let connected = daemon
        .host
        .connect_session(Request::with_metadata(
            ConnectSessionRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: started.session_id.clone(),
            },
            RequestMetadata::over(RequestTransport::InProcess),
        ))
        .await
        .expect("a local connect needs no integration")
        .into_inner();
    assert_eq!(connected, ConnectSessionResponse::default());

    // And once its agent has ended — the stub prints its argv and exits — it resumes on the same
    // host
    daemon.agent_has_ended(&started.session_id).await;
    let resumed = daemon
        .host
        .resume_session(Request::direct(ResumeSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: started.session_id.clone(),
            legacy_connect: false,
        }))
        .await
        .expect("a session resumes with no integration wired")
        .into_inner();
    assert_eq!(
        (resumed.session_id.as_str(), resumed.livekit_room.as_str()),
        (started.session_id.as_str(), "")
    );

    // And deleting it removes it, with no room to close
    daemon
        .host
        .delete_session(Request::direct(DeleteSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: started.session_id.clone(),
        }))
        .await
        .expect("a session deletes with no integration wired");
    assert!(
        !session_dir.exists(),
        "the deleted session's directory {session_dir:?} must be gone"
    );
}
