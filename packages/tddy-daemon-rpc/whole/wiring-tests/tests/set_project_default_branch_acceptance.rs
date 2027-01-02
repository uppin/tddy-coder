//! Acceptance: `SetProjectDefaultBranch` persists a project's default branch, and `ProjectEntry`
//! surfaces the stored `main_branch_ref` so clients (the Projects UI) can read it back.
//!
//! This file references the not-yet-existing `SetProjectDefaultBranch` RPC and the new
//! `ProjectEntry.main_branch_ref` field, so it fails to compile until the feature is implemented.
//!
//! PRD: docs/ft/web/projects-screen-multi-host.md § Default branch;
//!      docs/ft/coder/git-integration-base-ref.md § API and tooling surface.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use tddy_daemon_kernel::config::DaemonConfig;
use tddy_daemon_kernel::user_paths;
use tddy_daemon_livekit::livekit_peer_discovery::LiveKitDiscoveryHandles;
use tddy_daemon_rpc::test_util::TestDaemon;
use tddy_host_service::multi_host::{EligibleDaemonSource, LocalOnlyEligibleDaemonSource};
use tddy_projects::project_storage;
use tddy_rpc::{Code, Request};
use tddy_service::proto::project::{
    ListProjectsRequest, ProjectService as ProjectServiceTrait, SetProjectDefaultBranchRequest,
};
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_session_lifecycle::test_util::TEST_TOKEN;

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

const PROJECT_ID: &str = "11111111-2222-4333-8444-555555555555";

fn test_config(os_user: &str) -> DaemonConfig {
    let yaml = "";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yaml");
    std::fs::write(&path, yaml).unwrap();
    std::mem::forget(dir);
    std::fs::write(
        std::path::Path::new(&(path))
            .parent()
            .expect("a config directory")
            .join("users.yaml"),
        format!("- github_user: \"testuser\"\n  os_user: \"{os_user}\"\n"),
    )
    .unwrap();
    DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).unwrap()
}

fn test_service(config: DaemonConfig, tddy_data_dir: PathBuf) -> TestDaemon {
    let sessions_base = tddy_data_dir.clone();
    let sessions_base_resolver: SessionsBaseResolver =
        Arc::new(move |_| Some(sessions_base.clone()));
    let user_resolver: UserResolver =
        Arc::new(|token| (token == TEST_TOKEN).then(|| "testuser".to_string()));
    let eligible: Arc<dyn EligibleDaemonSource> =
        Arc::new(LocalOnlyEligibleDaemonSource::for_config(&config));
    TestDaemon::from_host(
        DaemonSessionHost::new(
            tddy_fs_testing::disk_fs(),
            config.clone(),
            sessions_base_resolver,
            tddy_data_dir,
            user_resolver,
            None,
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
            tddy_daemon_livekit::peer_routing::peer_routing_over(
                &config,
                Some(LiveKitDiscoveryHandles {
                    eligible_daemon_source: eligible,
                    common_room_livekit_room: Arc::new(tokio::sync::RwLock::new(None)),
                }),
            ),
            Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
            Arc::new(
                tddy_session_lifecycle::claude_cli_session::CliSessionManager::new(
                    tddy_fs_testing::disk_fs(),
                ),
            ),
            tddy_session_lifecycle::test_util::builtin_coding_agents(&tddy_fs_testing::disk_fs()),
            tddy_session_lifecycle_testing::a_host_assembly(),
        )
        .with_host_git(std::sync::Arc::new(tddy_git::GitCli))
        .with_session_tools(tddy_tool_engine::session_tools())
        .with_harness_profiles(std::sync::Arc::new(
            tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
        )),
    )
}

/// Register a legacy project (no stored default branch) directly in the registry.
fn given_a_registered_project(data_dir: &std::path::Path, os_user: &str) {
    let projects_dir = user_paths::projects_path_for_user(os_user, Some(data_dir)).unwrap();
    project_storage::add_project_on(
        &tddy_fs_testing::DiskFs,
        &projects_dir,
        project_storage::ProjectData {
            project_id: PROJECT_ID.to_string(),
            name: "alpha".to_string(),
            git_url: "https://example.com/alpha.git".to_string(),
            main_repo_path: "/home/dev/repos/alpha".to_string(),
            main_branch_ref: None,
            remote_name: None,
            host_repo_paths: HashMap::new(),
            accounts: Vec::new(),
            local_gh: false,
            home_session_id: None,
            orchestrator_defaults: None,
            lifecycle: Default::default(),
        },
    )
    .expect("seed project");
}

fn a_set_request(main_branch_ref: &str) -> SetProjectDefaultBranchRequest {
    SetProjectDefaultBranchRequest {
        session_token: TEST_TOKEN.to_string(),
        project_id: PROJECT_ID.to_string(),
        main_branch_ref: main_branch_ref.to_string(),
        daemon_instance_id: String::new(),
    }
}

#[tokio::test]
async fn set_project_default_branch_persists_the_ref_and_list_projects_reports_it() {
    // Given
    let os_user = std::env::var("USER").expect("USER must be set for passwd-backed projects path");
    let data_dir = tempfile::tempdir().unwrap();
    given_a_registered_project(data_dir.path(), &os_user);
    let service = test_service(test_config(&os_user), data_dir.path().to_path_buf());

    // When — the operator sets the project's default branch to a remote branch
    service
        .set_project_default_branch(Request::direct(a_set_request("origin/main")))
        .await
        .expect("set_project_default_branch succeeds");

    // Then — ListProjects surfaces the stored default on the project entry
    let listed = service
        .list_projects(Request::direct(ListProjectsRequest {
            session_token: TEST_TOKEN.to_string(),
            local_only: true,
            ..ListProjectsRequest::default()
        }))
        .await
        .expect("list_projects succeeds")
        .into_inner();
    let entry = listed
        .projects
        .into_iter()
        .find(|p| p.project_id == PROJECT_ID)
        .expect("project is listed");
    assert_eq!(entry.main_branch_ref, "origin/main");

    // ...and it is durable in the registry.
    let projects_dir = user_paths::projects_path_for_user(&os_user, Some(data_dir.path())).unwrap();
    let stored =
        project_storage::find_project_on(&tddy_fs_testing::DiskFs, &projects_dir, PROJECT_ID)
            .unwrap()
            .unwrap();
    assert_eq!(stored.main_branch_ref.as_deref(), Some("origin/main"));
}

#[tokio::test]
async fn set_project_default_branch_accepts_a_slash_containing_remote_branch() {
    // Given
    let os_user = std::env::var("USER").expect("USER must be set for passwd-backed projects path");
    let data_dir = tempfile::tempdir().unwrap();
    given_a_registered_project(data_dir.path(), &os_user);
    let service = test_service(test_config(&os_user), data_dir.path().to_path_buf());

    // When
    service
        .set_project_default_branch(Request::direct(a_set_request("origin/release/2025")))
        .await
        .expect("multi-segment remote branch is a legal default");

    // Then
    let projects_dir = user_paths::projects_path_for_user(&os_user, Some(data_dir.path())).unwrap();
    let stored =
        project_storage::find_project_on(&tddy_fs_testing::DiskFs, &projects_dir, PROJECT_ID)
            .unwrap()
            .unwrap();
    assert_eq!(
        stored.main_branch_ref.as_deref(),
        Some("origin/release/2025")
    );
}

#[tokio::test]
async fn set_project_default_branch_rejects_an_unsafe_ref_without_mutating_the_registry() {
    // Given
    let os_user = std::env::var("USER").expect("USER must be set for passwd-backed projects path");
    let data_dir = tempfile::tempdir().unwrap();
    given_a_registered_project(data_dir.path(), &os_user);
    let service = test_service(test_config(&os_user), data_dir.path().to_path_buf());

    // When
    let result = service
        .set_project_default_branch(Request::direct(a_set_request("origin/main;rm -rf /")))
        .await;

    // Then — rejected as invalid_argument and the row keeps its previous (unset) default
    let err = result.expect_err("unsafe ref must be rejected");
    assert_eq!(err.code(), Code::InvalidArgument, "got: {err:?}");
    let projects_dir = user_paths::projects_path_for_user(&os_user, Some(data_dir.path())).unwrap();
    let stored =
        project_storage::find_project_on(&tddy_fs_testing::DiskFs, &projects_dir, PROJECT_ID)
            .unwrap()
            .unwrap();
    assert_eq!(
        stored.main_branch_ref, None,
        "a rejected set must not mutate the stored default"
    );
}

#[tokio::test]
async fn set_project_default_branch_rejects_an_unknown_project() {
    // Given
    let os_user = std::env::var("USER").expect("USER must be set for passwd-backed projects path");
    let data_dir = tempfile::tempdir().unwrap();
    let service = test_service(test_config(&os_user), data_dir.path().to_path_buf());

    // When — no project is registered
    let result = service
        .set_project_default_branch(Request::direct(SetProjectDefaultBranchRequest {
            session_token: TEST_TOKEN.to_string(),
            project_id: "does-not-exist".to_string(),
            main_branch_ref: "origin/main".to_string(),
            daemon_instance_id: String::new(),
        }))
        .await;

    // Then
    let err = result.expect_err("unknown project must be rejected");
    assert_eq!(err.code(), Code::NotFound, "got: {err:?}");
}
