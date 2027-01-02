//! Acceptance: a demo VM service that was given no demo-plan reader refuses a start, by name.

use std::sync::Arc;

use pretty_assertions::assert_eq;
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_demo_vm_service::activity_hub::DemoVmState;
use tddy_rpc::{Code, Request};
use tddy_service_interface::proto::demo_vm::StartDemoVmRequest;

const TEST_TOKEN: &str = "valid-token";
const TEST_USER: &str = "testuser";

/// A state over `data_dir` with one mapped user and neither port installed.
fn a_state_without_ports(data_dir: &std::path::Path) -> DemoVmState {
    let config_path = data_dir.join("config.yaml");
    std::fs::write(&config_path, "").expect("write test config");
    std::fs::write(
        data_dir.join("users.yaml"),
        "- github_user: \"testuser\"\n  os_user: \"testdev\"\n",
    )
    .expect("write test users");
    DemoVmState {
        demo_vm_state: Default::default(),
        tddy_data_dir: data_dir.to_path_buf(),
        user_resolver: Arc::new(|token| (token == TEST_TOKEN).then(|| TEST_USER.to_string())),
        rpc_activity: Default::default(),
        config: DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &config_path)
            .expect("load test config"),
        demo_plans: None,
        vm: None,
    }
}

#[tokio::test]
async fn starting_a_demo_vm_without_a_demo_plan_reader_is_a_failed_precondition() {
    // Given
    let base = tempfile::tempdir().expect("a sessions base");
    let state = a_state_without_ports(base.path());

    // When
    let started = state
        .start_demo_vm_at_coordinate(Request::direct(StartDemoVmRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: "a-session".to_string(),
        }))
        .await;

    // Then
    let status = started.expect_err("the start must be refused");
    assert_eq!(status.code, Code::FailedPrecondition);
    assert_eq!(
        status.message,
        "no demo plan reader is installed on this host"
    );
}
