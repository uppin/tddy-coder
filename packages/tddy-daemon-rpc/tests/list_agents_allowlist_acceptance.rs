//! Acceptance tests: `allowed_agents` config, `ListAgents` RPC, `ListTools` regression, and
//! `StartSession` rejection for agents outside the allowlist (PRD Testing Plan).

use std::path::PathBuf;
use std::sync::Arc;

use tddy_daemon_kernel_config::DaemonConfig;
use tddy_daemon_rpc::test_util::TestDaemon;
use tddy_rpc::{Code, Request};
use tddy_service_interface::proto::catalog::{CatalogService, ListAgentsRequest, ListToolsRequest};
use tddy_service_interface::proto::session::{
    SessionService as SessionServiceTrait, StartSessionRequest,
};
use tddy_session_lifecycle::connection_service::DaemonSessionHost;

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// Keeps the temp dir alive for the lifetime of the returned guard.
fn write_config(yaml: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("daemon.yaml");
    std::fs::write(&path, yaml).unwrap();
    std::fs::write(
        dir.path().join("users.yaml"),
        "- github_user: \"gh1\"\n  os_user: \"os1\"\n- github_user: \"u\"\n  os_user: \"u\"\n- github_user: \"testuser\"\n  os_user: \"testdev\"\n",
    )
    .unwrap();
    (dir, path)
}

fn service_with_config(config: DaemonConfig, sessions_base: PathBuf) -> TestDaemon {
    let tddy_data_dir = sessions_base.clone();
    let sessions_base_resolver: SessionsBaseResolver =
        Arc::new(move |_| Some(sessions_base.clone()));
    let user_resolver: UserResolver = Arc::new(|token| {
        if token == "valid-token" {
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
            tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&config),
            Arc::new(tddy_daemon_kernel_api::api::operator_channel::NoOperatorChannel),
            Arc::new(
                tddy_session_lifecycle::claude_cli_session::CliSessionManager::new(
                    tddy_fs_testing::disk_fs(),
                ),
            ),
            tddy_session_lifecycle::test_util::builtin_coding_agents(&tddy_fs_testing::disk_fs()),
            tddy_session_lifecycle_testing::a_host_assembly(),
        )
        .with_harness_profiles(std::sync::Arc::new(
            tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
        )),
    )
}

/// **daemon_config_allowed_agents_deserializes**: YAML `allowed_agents` yields expected ids/labels;
/// unknown fields under an agent entry are rejected (`deny_unknown_fields`).
#[test]
fn daemon_config_allowed_agents_deserializes() {
    // Given
    let yaml = r#"
allowed_tools:
  - path: /bin/true
    label: "true"
allowed_agents:
  - id: custom-a
    label: Custom A
  - id: custom-b
"#;
    let (_dir, path) = write_config(yaml);

    // When
    let config = DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path)
        .expect("config with allowed_agents must parse");

    // Then
    assert_eq!(config.allowed_agents.len(), 2);
    assert_eq!(config.allowed_agents[0].id, "custom-a");
    assert_eq!(config.allowed_agents[0].label.as_deref(), Some("Custom A"));
    assert_eq!(config.allowed_agents[1].id, "custom-b");
    assert_eq!(config.allowed_agents[1].label.as_deref(), None);

    let bad_yaml = r#"
allowed_agents:
  - id: x
    typo_not_allowed: "y"
"#;
    let (_bad_dir, bad_path) = write_config(bad_yaml);
    assert!(
        DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &bad_path).is_err(),
        "unknown fields on allowed_agents entries must be rejected"
    );
}

/// **connection_service_list_agents_returns_config**: `ListAgents` matches config order and content;
/// hardcoded defaults such as `claude` must not appear when absent from config.
#[tokio::test]
async fn connection_service_list_agents_returns_config() {
    // Given
    let yaml = r#"
allowed_agents:
  - id: zebra-backend
    label: Zebra
  - id: alpha-backend
allowed_tools:
  - path: /bin/true
    label: t
"#;
    let (_dir, path) = write_config(yaml);
    let config = DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).unwrap();
    let _sessions_tmp = tempfile::tempdir().unwrap();
    let sessions_base = _sessions_tmp.path().to_path_buf();
    let service = service_with_config(config, sessions_base);

    // When
    let response = service
        .list_agents(Request::direct(ListAgentsRequest {}))
        .await
        .expect("ListAgents must succeed");
    let agents = response.into_inner().agents;

    // Then
    assert_eq!(agents.len(), 2);
    assert_eq!(agents[0].id, "zebra-backend");
    assert_eq!(agents[0].label, "Zebra");
    assert_eq!(agents[1].id, "alpha-backend");
    assert_eq!(agents[1].label, "alpha-backend");
    assert!(
        !agents.iter().any(|a| a.id == "claude"),
        "ListAgents must not inject hardcoded agent ids"
    );
}

/// **list_agents_lists_harness_profiles**: a harness profile in `<tddyhome>/agents/` is listed
/// after the configured agents, labelled by its `label`, or by its name when it has none.
#[tokio::test]
async fn list_agents_lists_harness_profiles() {
    // Given
    let yaml = r#"
allowed_agents:
  - id: claude
    label: Claude
"#;
    let (_dir, path) = write_config(yaml);
    let config = DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).unwrap();
    let sessions_tmp = tempfile::tempdir().unwrap();
    let agents_dir = sessions_tmp.path().join("agents");
    std::fs::create_dir_all(&agents_dir).unwrap();
    std::fs::write(
        agents_dir.join("a-claude-on-meta.yaml"),
        "name: claude-on-meta\nlabel: Claude Code · Meta Wonder\nharness: claude-cli\nprovider_account: meta-hackathon\nmodel: muse-wonder-1.0\n",
    )
    .unwrap();
    std::fs::write(
        agents_dir.join("b-opencode-on-meta.yaml"),
        "name: opencode-on-meta\nharness: opencode-cli\nprovider_account: meta-hackathon\nmodel: muse-wonder-1.0\n",
    )
    .unwrap();
    let service = service_with_config(config, sessions_tmp.path().to_path_buf());

    // When
    let agents = service
        .list_agents(Request::direct(ListAgentsRequest {}))
        .await
        .expect("ListAgents must succeed")
        .into_inner()
        .agents;

    // Then
    let rows: Vec<(&str, &str)> = agents
        .iter()
        .map(|a| (a.id.as_str(), a.label.as_str()))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("claude", "Claude"),
            ("claude-on-meta", "Claude Code · Meta Wonder"),
            ("opencode-on-meta", "opencode-on-meta"),
        ]
    );
}

/// **list_tools_unchanged_with_new_config_field**: `allowed_agents` alongside `allowed_tools` does
/// not change `ListTools` mapping.
#[tokio::test]
async fn list_tools_unchanged_with_new_config_field() {
    // Given
    let yaml = r#"
allowed_tools:
  - path: /first/tool
    label: First
  - path: /second/tool
allowed_agents:
  - id: only-agent
    label: Only
"#;
    let (_dir, path) = write_config(yaml);
    let config = DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).unwrap();
    let _sessions_tmp = tempfile::tempdir().unwrap();
    let sessions_base = _sessions_tmp.path().to_path_buf();
    let service = service_with_config(config, sessions_base);

    // When
    let response = service
        .list_tools(Request::direct(ListToolsRequest {}))
        .await
        .expect("ListTools must succeed");
    let tools = response.into_inner().tools;

    // Then
    assert_eq!(tools.len(), 2);
    assert_eq!(tools[0].path, "/first/tool");
    assert_eq!(tools[0].label, "First");
    assert_eq!(tools[1].path, "/second/tool");
    assert_eq!(tools[1].label, "/second/tool");
}

/// **start_session_unknown_agent_rejected**: non-empty `agent` not present in `allowed_agents` must
/// fail before LiveKit/project resolution with an actionable `invalid_argument` status.
#[tokio::test]
async fn start_session_unknown_agent_rejected() {
    // Given
    let yaml = r#"
allowed_agents:
  - id: permitted-agent
    label: Permitted
"#;
    let (_dir, path) = write_config(yaml);
    let config = DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).unwrap();
    let _sessions_tmp = tempfile::tempdir().unwrap();
    let sessions_base = _sessions_tmp.path().to_path_buf();
    let service = service_with_config(config, sessions_base);
    let request = Request::direct(StartSessionRequest {
        session_token: "valid-token".to_string(),
        tool_path: "/bin/true".to_string(),
        project_id: "ignored-before-validation-order".to_string(),
        agent: "unknown-agent-id".to_string(),
        daemon_instance_id: String::new(),
        recipe: String::new(),
        session_type: String::new(),
        model: String::new(),
        branch_worktree_intent: String::new(),
        new_branch_name: String::new(),
        selected_integration_base_ref: String::new(),
        selected_branch_to_work_on: String::new(),
        initial_prompt: String::new(),
        permission_mode: String::new(),
        work_queue_parent: String::new(),
        sandbox: false,
        managed_codebase: false,
        specialized_agents: vec![],
        ..Default::default()
    });

    // When
    let err = service
        .start_session(request)
        .await
        .expect_err("unknown agent must be rejected");

    // Then
    assert_eq!(err.code, Code::InvalidArgument);
    let msg = err.message.to_ascii_lowercase();
    assert!(
        msg.contains("allowed_agents") || msg.contains("not listed"),
        "message should mention allowlist; got: {}",
        err.message
    );
}

/// **start_session_as_a_harness_profile_resolves_its_account**: a profile's name passes the agent
/// gate and the start goes on to resolve the profile's account in the starter's vault — here there
/// is none, so the start is refused naming the profile rather than started on the vendor.
#[tokio::test]
async fn start_session_as_a_harness_profile_resolves_its_account() {
    // Given
    let yaml = r#"
allowed_agents:
  - id: permitted-agent
"#;
    let (_dir, path) = write_config(yaml);
    let config = DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).unwrap();
    let sessions_tmp = tempfile::tempdir().unwrap();
    let agents_dir = sessions_tmp.path().join("agents");
    std::fs::create_dir_all(&agents_dir).unwrap();
    std::fs::write(
        agents_dir.join("claude-on-meta.yaml"),
        "name: claude-on-meta\nharness: claude-cli\nprovider_account: meta-hackathon\nmodel: muse-wonder-1.0\n",
    )
    .unwrap();
    let service = service_with_config(config, sessions_tmp.path().to_path_buf());

    // When
    let err = service
        .start_session(Request::direct(StartSessionRequest {
            session_token: "valid-token".to_string(),
            project_id: "no-such-project".to_string(),
            agent: "claude-on-meta".to_string(),
            ..Default::default()
        }))
        .await
        .expect_err("no vault holds the profile's account");

    // Then
    assert_eq!(err.code, Code::FailedPrecondition, "{}", err.message);
    assert!(
        err.message.contains("claude-on-meta") && err.message.contains("meta-hackathon"),
        "{}",
        err.message
    );
}
