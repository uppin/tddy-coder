//! Acceptance: a session host that was given no session files and no workflow-recipe ports refuses
//! what needs them. Listing sessions, through `ListSessions` and through the `WatchSessions` feed,
//! fails without session files (which hold the recipe manifests) rather than dropping the context
//! documents; a demo VM start fails on a host given no demo VM service; a managed start or resume
//! fails without the workflow recipes.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use pretty_assertions::assert_eq;
use prost::Message as _;
use tddy_core::testing::{a_session_metadata, write_session_yaml};
use tddy_rpc::{Code, Request, RequestMetadata, RequestTransport, RpcMessage, RpcResult, Status};
use tddy_service_interface::proto::demo_vm::StartDemoVmRequest;
use tddy_service_interface::proto::session::{
    ListSessionsRequest, ResumeSessionRequest, SessionService, StartSessionRequest,
    WatchSessionsRequest,
};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_session_lifecycle::test_util::{
    builtin_coding_agents, test_config, TEST_TOKEN, TEST_USER,
};

const THE_FEED_GIVES_UP_WITHIN: Duration = Duration::from_secs(45);

/// A host as `DaemonSessionHost::new` leaves it: no recipe port installed.
fn a_host_without_recipe_ports(sessions_base: PathBuf) -> DaemonSessionHost {
    let config = test_config(tddy_fs_testing::disk_fs());
    let base = sessions_base.clone();
    DaemonSessionHost::new(
        tddy_fs_testing::disk_fs(),
        config.clone(),
        Arc::new(move |_| Some(base.clone())),
        sessions_base,
        Arc::new(|token| (token == TEST_TOKEN).then(|| TEST_USER.to_string())),
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&config),
        Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
        Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
        builtin_coding_agents(&tddy_fs_testing::disk_fs()),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_host_git(tddy_git_testing::repo_git())
}

fn a_sessions_base() -> tempfile::TempDir {
    let base = tempfile::tempdir().expect("a sessions base");
    std::fs::create_dir_all(base.path().join(tddy_core::output::SESSIONS_SUBDIR))
        .expect("the sessions directory");
    base
}

/// Writes under the sessions directory until dropped, so the feed lists again without waiting for
/// its fallback interval.
fn keep_changing(sessions_base: &Path) -> tokio::task::JoinHandle<()> {
    let sessions = sessions_base.join(tddy_core::output::SESSIONS_SUBDIR);
    tokio::spawn(async move {
        for change in 0.. {
            std::fs::create_dir_all(sessions.join(format!("change-{change}")))
                .expect("a change under the sessions directory");
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    })
}

#[track_caller]
fn assert_names_the_missing_session_files(status: &Status) {
    assert!(
        status
            .message
            .contains("no session files are installed on this host"),
        "unexpected refusal: {}",
        status.message
    );
}

const PROJECT_ID: &str = "a-managed-project";

/// A host with no recipe port whose `claude` is a script that touches `started` when it runs, over
/// a registered project with an `origin`.
struct AManagedHostWithoutRecipes {
    host: DaemonSessionHost,
    manager: Arc<CliSessionManager>,
    sessions_base: tempfile::TempDir,
    started: PathBuf,
    repo: tempfile::TempDir,
    _stub: tempfile::TempDir,
}

fn a_managed_host_without_recipes() -> AManagedHostWithoutRecipes {
    let repo = tempfile::tempdir().expect("a repository");
    let git = |args: &[&str]| {
        let status = tddy_workspace_bins::git_stub::command()
            .args(args)
            .current_dir(repo.path())
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "t@t.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "t@t.com")
            .output()
            .expect("git runs")
            .status;
        assert!(status.success(), "git {args:?} failed");
    };
    git(&["init", "-b", "main"]);
    git(&["commit", "--allow-empty", "-m", "init"]);
    git(&["remote", "add", "origin", repo.path().to_str().unwrap()]);
    git(&["push", "-u", "origin", "main"]);

    let sessions_base = a_sessions_base();
    let projects = sessions_base.path().join("projects");
    std::fs::create_dir_all(&projects).expect("the projects directory");
    std::fs::write(
        projects.join("projects.yaml"),
        format!(
            "projects:\n  - project_id: {PROJECT_ID}\n    name: managed\n    git_url: \"\"\n    main_repo_path: {}\n",
            repo.path().display()
        ),
    )
    .expect("the project is registered");

    let stub = tempfile::tempdir().expect("a stub directory");
    let started = stub.path().join("started");
    let claude = stub.path().join("claude");
    tddy_testing_commons::remote_target::write_executable(
        &claude,
        &format!(
            "#!/bin/sh\ntouch '{}'\nexec cat >/dev/null\n",
            started.display()
        ),
    );

    // A real OS user: an agent launch resolves it before it reaches the recipe.
    let user = tddy_testing_commons::os_user::this_os_user().name;
    let config_path = stub.path().join("daemon.yaml");
    std::fs::write(&config_path, "\n").expect("the daemon config");
    std::fs::write(
        stub.path().join("users.yaml"),
        format!("- github_user: \"{user}\"\n  os_user: \"{user}\"\n"),
    )
    .expect("the user mapping");
    let config =
        tddy_daemon_kernel::config::DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &config_path)
            .expect("the config parses");
    let base = sessions_base.path().to_path_buf();
    let resolved_base = base.clone();
    let manager = Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs()));
    let host = DaemonSessionHost::new(
        tddy_fs_testing::disk_fs(),
        config.clone(),
        Arc::new(move |_| Some(resolved_base.clone())),
        base,
        Arc::new(move |token| (token == TEST_TOKEN).then(|| user.clone())),
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&config),
        Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
        Arc::clone(&manager),
        tddy_session_lifecycle::test_util::coding_agents_with_binaries(
            &tddy_fs_testing::disk_fs(),
            tddy_actions_testing::a_tool_host_with_envs_on(tddy_fs_testing::disk_fs()),
            &[("claude", claude.as_path())],
        ),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_host_git(tddy_git_testing::repo_git())
    .with_harness_profiles(Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ));
    AManagedHostWithoutRecipes {
        host,
        manager,
        sessions_base,
        started,
        repo,
        _stub: stub,
    }
}

#[track_caller]
fn assert_refused_for_want_of_recipes(status: &Status) {
    assert_eq!(
        (status.code, status.message.as_str()),
        (
            Code::FailedPrecondition,
            "this session host was given no workflow recipes"
        )
    );
}

#[tokio::test]
async fn a_managed_start_on_a_host_with_no_recipes_is_refused_and_starts_no_agent() {
    // Given
    let daemon = a_managed_host_without_recipes();

    // When
    let started = daemon
        .host
        .start_session(Request::direct(StartSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            project_id: PROJECT_ID.to_string(),
            session_type: "claude-cli".to_string(),
            model: "claude-opus-4-8".to_string(),
            recipe: "tdd".to_string(),
            managed_codebase: true,
            ..Default::default()
        }))
        .await;

    // Then
    assert_refused_for_want_of_recipes(&started.expect_err("the start must be refused"));
    assert!(!daemon.started.exists(), "no agent is started");
}

#[tokio::test]
async fn resuming_a_managed_session_on_a_host_with_no_recipes_is_refused_and_starts_no_agent() {
    // Given — an inactive claude-cli session whose record names a recipe
    let daemon = a_managed_host_without_recipes();
    let session_id = "01900000-0000-7000-8000-0000000000ab";
    let session_dir = daemon
        .sessions_base
        .path()
        .join(tddy_core::output::SESSIONS_SUBDIR)
        .join(session_id);
    std::fs::create_dir_all(&session_dir).expect("the session directory");
    let mut record = a_session_metadata()
        .with_session_id(session_id)
        .with_project_id(PROJECT_ID)
        .with_repo_path(daemon.repo.path().display().to_string())
        .build();
    record.session_type = Some("claude-cli".to_string());
    record.recipe = Some("tdd".to_string());
    record.model = Some("claude-opus-4-8".to_string());
    write_session_yaml(&tddy_fs_testing::DiskFs, &session_dir, &record);

    // When
    let resumed = daemon
        .host
        .resume_session(Request::direct(ResumeSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: session_id.to_string(),
            legacy_connect: false,
        }))
        .await;

    // Then
    assert_refused_for_want_of_recipes(&resumed.expect_err("the resume must be refused"));
    assert!(daemon.manager.get(session_id).await.is_none());
    assert!(!daemon.started.exists(), "no agent is started");
}

#[tokio::test]
async fn listing_sessions_without_session_files_is_a_failed_precondition() {
    // Given
    let base = a_sessions_base();
    let host = a_host_without_recipe_ports(base.path().to_path_buf());

    // When
    let listed = host
        .list_sessions(Request::direct(ListSessionsRequest {
            session_token: TEST_TOKEN.to_string(),
            ..Default::default()
        }))
        .await;

    // Then
    let status = listed.expect_err("the listing must be refused");
    assert_eq!(status.code, Code::FailedPrecondition);
    assert_names_the_missing_session_files(&status);
}

#[tokio::test]
async fn a_session_watch_without_session_files_ends_with_the_refusal() {
    // Given
    let base = a_sessions_base();
    let host = a_host_without_recipe_ports(base.path().to_path_buf());

    // When — the feed's own lister fails, and fails again on the next change
    let mut watched = host
        .watch_sessions(Request::direct(WatchSessionsRequest {
            session_token: TEST_TOKEN.to_string(),
            ..Default::default()
        }))
        .await
        .expect("the watch opens")
        .into_inner();
    let changes = keep_changing(base.path());
    let first = tokio::time::timeout(THE_FEED_GIVES_UP_WITHIN, watched.next())
        .await
        .expect("the feed must give up")
        .expect("the stream says why before it ends");
    changes.abort();

    // Then
    let status = first.expect_err("no list may be pushed");
    assert_names_the_missing_session_files(&status);
}

#[tokio::test]
async fn starting_a_demo_vm_on_a_host_without_the_demo_vm_service_is_a_failed_precondition() {
    // Given
    let base = a_sessions_base();
    let host = Arc::new(a_host_without_recipe_ports(base.path().to_path_buf()));

    // When — the call goes through the entry the host lists
    let started = host
        .demo_vm_entry()
        .service
        .handle_rpc(
            "demo_vm.DemoVmService",
            "StartDemoVm",
            &RpcMessage::new(
                StartDemoVmRequest {
                    session_token: TEST_TOKEN.to_string(),
                    session_id: "a-session".to_string(),
                }
                .encode_to_vec(),
                RequestMetadata::over(RequestTransport::Direct),
            ),
        )
        .await;

    // Then
    let RpcResult::Unary(answered) = started else {
        panic!("StartDemoVm is unary");
    };
    let status = answered.expect_err("the start must be refused");
    assert_eq!(status.code, Code::FailedPrecondition);
    assert_eq!(
        status.message,
        "no demo VM service is installed on this host"
    );
}
