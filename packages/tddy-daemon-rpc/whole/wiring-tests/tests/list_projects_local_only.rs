//! Acceptance: `ListProjects` with `local_only = true` returns only the local registry's rows and
//! skips peer fan-out; with `local_only = false` it merges peer rows. The flag is what breaks the
//! recursion when a daemon fans out to peers (PRD docs/ft/web/projects-screen-multi-host.md).

use std::path::PathBuf;
use std::sync::Arc;

use tddy_daemon_kernel::config::DaemonConfig;
use tddy_daemon_livekit::livekit_peer_discovery::LiveKitDiscoveryHandles;
use tddy_daemon_rpc::test_util::TestDaemon;
use tddy_host_service::multi_host::{DaemonInstanceId, EligibleDaemonInfo, EligibleDaemonSource};
use tddy_rpc::Request;
use tddy_service::proto::project::{
    ListProjectsRequest, ProjectEntry as ProtoProjectEntry, ProjectService as ProjectServiceTrait,
};
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_session_lifecycle::test_util::TEST_TOKEN;

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

const PEER_MARKER: &str = "bbbbbbbb-cccc-4ddd-8eee-ffffffffffff";

/// Contributes peer `ListProjects` rows so the merge path has something to include.
struct PeerProjectsSource;

#[async_trait::async_trait]
impl EligibleDaemonSource for PeerProjectsSource {
    fn list_eligible_daemons(&self) -> Vec<EligibleDaemonInfo> {
        vec![EligibleDaemonInfo {
            instance_id: DaemonInstanceId("server-2".to_string()),
            label: "server-2".to_string(),
        }]
    }

    async fn peer_project_entries(&self, session_token: &str) -> Vec<ProtoProjectEntry> {
        if session_token != TEST_TOKEN {
            return vec![];
        }
        vec![ProtoProjectEntry {
            project_id: PEER_MARKER.to_string(),
            name: "peer-a".to_string(),
            git_url: "https://example.com/a.git".to_string(),
            main_repo_path: "/peer/a".to_string(),
            daemon_instance_id: "server-2".to_string(),
            main_branch_ref: String::new(),
            default_remote: String::new(),
            accounts: Vec::new(),
            local_gh: false,
            home_session_id: String::new(),
            orchestrator_defaults: None,
            ..ProtoProjectEntry::default()
        }]
    }
}

fn test_config_for_os_user(os_user: &str) -> DaemonConfig {
    let yaml = r#"
"#;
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

fn test_service(os_user: &str) -> TestDaemon {
    let data_dir = tempfile::tempdir().unwrap().path().to_path_buf();
    let sessions_base = data_dir.clone();
    let sessions_base_resolver: SessionsBaseResolver =
        Arc::new(move |_| Some(sessions_base.clone()));
    let user_resolver: UserResolver =
        Arc::new(|token| (token == TEST_TOKEN).then(|| "testuser".to_string()));
    TestDaemon::from_host(
        DaemonSessionHost::new(
            tddy_fs_testing::disk_fs(),
            test_config_for_os_user(os_user),
            sessions_base_resolver,
            data_dir,
            user_resolver,
            None,
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
            tddy_daemon_livekit::peer_routing::peer_routing_over(
                &test_config_for_os_user(os_user),
                Some(LiveKitDiscoveryHandles {
                    eligible_daemon_source: Arc::new(PeerProjectsSource),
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

fn count_marker_rows(projects: Vec<ProtoProjectEntry>) -> usize {
    projects
        .into_iter()
        .filter(|p| p.project_id == PEER_MARKER)
        .count()
}

#[tokio::test]
async fn list_projects_with_local_only_skips_peer_fan_out() {
    // Given
    let os_user = std::env::var("USER").expect("USER must be set for passwd-backed projects path");
    let service = test_service(&os_user);

    // When
    let response = service
        .list_projects(Request::direct(ListProjectsRequest {
            session_token: TEST_TOKEN.to_string(),
            local_only: true,
            ..ListProjectsRequest::default()
        }))
        .await
        .expect("list_projects succeeds");

    // Then — no peer rows are merged in
    assert_eq!(
        count_marker_rows(response.into_inner().projects),
        0,
        "local_only must return only the local registry's rows and skip peer fan-out"
    );
}

#[tokio::test]
async fn list_projects_without_local_only_merges_peer_rows() {
    // Given
    let os_user = std::env::var("USER").expect("USER must be set for passwd-backed projects path");
    let service = test_service(&os_user);

    // When
    let response = service
        .list_projects(Request::direct(ListProjectsRequest {
            session_token: TEST_TOKEN.to_string(),
            local_only: false,
            ..ListProjectsRequest::default()
        }))
        .await
        .expect("list_projects succeeds");

    // Then — the eligible peer's project row is merged in
    assert_eq!(
        count_marker_rows(response.into_inner().projects),
        1,
        "default ListProjects must merge rows from eligible peer daemons"
    );
}
