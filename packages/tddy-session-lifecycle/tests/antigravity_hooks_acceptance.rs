//! Acceptance test: Antigravity SessionStart hook persists conversationId and modelName for resume.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use pretty_assertions::assert_eq;
use tddy_agent_launch::current_conversation_id;
use tddy_coding_agent_specs::embedded_spec;
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_core::session_metadata::{read_session_metadata_on, write_session_metadata_on};
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_rpc::Request;
use tddy_service_interface::proto::activity::{ActivityService as _, ReportSessionStatusRequest};
use tddy_session_lifecycle::connection_service::DaemonSessionHost;

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

const TEST_HOOK_TOKEN: &str = "tok-agy";
const TEST_OS_USER: &str = "testuser";

fn minimal_service(sessions_base: PathBuf) -> DaemonSessionHost {
    let config = DaemonConfig::default();
    let tddy_data_dir = sessions_base.clone();
    let sessions_base_resolver: SessionsBaseResolver =
        Arc::new(move |_| Some(sessions_base.clone()));
    let user_resolver: UserResolver = Arc::new(|token| {
        if token == "valid-token" {
            Some(TEST_OS_USER.to_string())
        } else {
            None
        }
    });
    DaemonSessionHost::new(
        tddy_fs_testing::disk_fs(),
        config.clone(),
        sessions_base_resolver,
        tddy_data_dir,
        user_resolver,
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&config),
        Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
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
    ))
}

#[tokio::test]
async fn antigravity_session_start_hook_records_conversation_id_and_model_for_resume() {
    // Given a persisted antigravity-cli session directory with a hook token and no model yet
    let temp = tempfile::tempdir().expect("tempdir");
    let sessions_base = temp.path().to_path_buf();
    let session_id = "agy-hook-conv-1";
    let session_dir = unified_session_dir_path(&sessions_base, session_id);
    std::fs::create_dir_all(&session_dir).expect("create session directory");
    let initial_meta = tddy_core::testing::a_session_metadata()
        .with_session_id(session_id)
        .with_project_id("test-proj")
        .with_session_type("antigravity-cli")
        .with_hook_token(TEST_HOOK_TOKEN)
        .build();
    write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &initial_meta)
        .expect("write initial session metadata");
    let service = minimal_service(sessions_base);
    let spec = embedded_spec("antigravity").expect("antigravity.yaml is built in");

    // When Antigravity's SessionStart hook reports conversationId and modelName
    let hook_fields = HashMap::from([
        ("conversationId".to_string(), "conv-agy-77".to_string()),
        ("modelName".to_string(), "gemini-3-pro".to_string()),
        ("lastUserInput".to_string(), "fix the build".to_string()),
    ]);
    let response = service
        .activity_service()
        .report_session_status(Request::direct(ReportSessionStatusRequest {
            session_id: session_id.to_string(),
            hook_token: TEST_HOOK_TOKEN.to_string(),
            os_user: TEST_OS_USER.to_string(),
            status: "Started".to_string(),
            message: String::new(),
            hook_event_name: "SessionStart".to_string(),
            tool_name: String::new(),
            tool_input_json: String::new(),
            agent_conversation_id: "conv-agy-77".to_string(),
            hook_fields,
        }))
        .await
        .expect("report_session_status succeeds");
    assert!(response.into_inner().ok);

    // Then the persisted metadata exposes conversationId for resume and records the model
    let persisted = read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir)
        .expect("read persisted session metadata");
    assert_eq!(
        current_conversation_id(&persisted, &spec),
        Some("conv-agy-77")
    );
    assert_eq!(persisted.model.as_deref(), Some("gemini-3-pro"));
}
