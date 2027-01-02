//! Acceptance: aggregated `ListProjects` merges registry rows from eligible daemons so the same
//! `project_id` can appear twice with distinct `daemon_instance_id` tags (PRD multi-daemon).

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

fn test_config_for_os_user(os_user: &str) -> DaemonConfig {
    let yaml = r#"
"#;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yaml");
    std::fs::write(&path, yaml).unwrap();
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

fn test_service(
    sessions_base: PathBuf,
    os_user: &str,
    eligible: Arc<dyn EligibleDaemonSource>,
) -> TestDaemon {
    let config = test_config_for_os_user(os_user);
    let tddy_data_dir = sessions_base.clone();
    let sessions_base_resolver: SessionsBaseResolver =
        Arc::new(move |_| Some(sessions_base.clone()));
    let user_resolver: UserResolver = Arc::new(|token| {
        if token == TEST_TOKEN {
            Some("testuser".to_string())
        } else {
            None
        }
    });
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

/// Drives `peer_project_entries` so merge produces two rows for the same `project_id`.
struct TestPeerProjectsSource;

#[async_trait::async_trait]
impl EligibleDaemonSource for TestPeerProjectsSource {
    fn list_eligible_daemons(&self) -> Vec<EligibleDaemonInfo> {
        vec![
            EligibleDaemonInfo {
                instance_id: DaemonInstanceId("workstation-1".to_string()),
                label: "workstation-1".to_string(),
            },
            EligibleDaemonInfo {
                instance_id: DaemonInstanceId("server-2".to_string()),
                label: "server-2".to_string(),
            },
        ]
    }

    async fn peer_project_entries(&self, session_token: &str) -> Vec<ProtoProjectEntry> {
        if session_token != TEST_TOKEN {
            return vec![];
        }
        let marker = "bbbbbbbb-cccc-4ddd-8eee-ffffffffffff";
        vec![
            ProtoProjectEntry {
                project_id: marker.to_string(),
                name: "peer-a".to_string(),
                git_url: "https://example.com/a.git".to_string(),
                main_repo_path: "/peer/a".to_string(),
                daemon_instance_id: "workstation-1".to_string(),
                main_branch_ref: String::new(),
                default_remote: String::new(),
                accounts: Vec::new(),
                local_gh: false,
                home_session_id: String::new(),
                orchestrator_defaults: None,
                ..ProtoProjectEntry::default()
            },
            ProtoProjectEntry {
                project_id: marker.to_string(),
                name: "peer-b".to_string(),
                git_url: "https://example.com/b.git".to_string(),
                main_repo_path: "/peer/b".to_string(),
                daemon_instance_id: "server-2".to_string(),
                main_branch_ref: String::new(),
                default_remote: String::new(),
                accounts: Vec::new(),
                local_gh: false,
                home_session_id: String::new(),
                orchestrator_defaults: None,
                ..ProtoProjectEntry::default()
            },
        ]
    }
}

#[tokio::test]
async fn list_projects_merges_entries_tagged_with_daemon_instance_id() {
    // Given
    let os_user = std::env::var("USER").expect("USER must be set for passwd-backed projects path");
    let service = test_service(
        tempfile::tempdir().unwrap().path().to_path_buf(),
        &os_user,
        Arc::new(TestPeerProjectsSource),
    );
    let marker = "bbbbbbbb-cccc-4ddd-8eee-ffffffffffff";

    // When
    let response = service
        .list_projects(Request::direct(ListProjectsRequest {
            session_token: TEST_TOKEN.to_string(),
            local_only: false,
            ..ListProjectsRequest::default()
        }))
        .await
        .expect("list_projects succeeds");

    // Then
    let rows: Vec<_> = response
        .into_inner()
        .projects
        .into_iter()
        .filter(|p| p.project_id == marker)
        .collect();

    assert_eq!(
        rows.len(),
        2,
        "aggregated ListProjects must return one row per (project_id, hosting daemon); \
         expected two rows for the same project_id from two eligible daemons (PRD)"
    );
    assert_ne!(
        rows[0].daemon_instance_id, rows[1].daemon_instance_id,
        "merged duplicate project_id rows must keep distinct daemon_instance_id tags"
    );
}
