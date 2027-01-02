//! The deployment profiles a session may use, over `HostService` (`#remote-deploy` 4/8).
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-session-assignment.md

use std::sync::Arc;

use tddy_deploy::assignment_store::FileAssignmentStore;
use tddy_host_service::test_util::{test_service, TEST_TOKEN};
use tddy_rpc::Request;
use tddy_service_interface::proto::host::{
    HostService, ListSessionDeployProfilesRequest, SessionDeployProfile,
    SetSessionDeployProfilesRequest,
};
use tempfile::TempDir;

fn the_mac_ios_simulator() -> SessionDeployProfile {
    SessionDeployProfile {
        daemon_instance_id: "mantas-mac".to_string(),
        profile_id: "ios-sim-dev-client".to_string(),
        grant_id: "grant-1".to_string(),
    }
}

#[tokio::test]
async fn the_host_service_sets_and_lists_a_sessions_profiles() {
    // Given
    let data = TempDir::new().unwrap();
    let service_dir = TempDir::new().unwrap();
    let service = test_service(service_dir.path(), tddy_fs_testing::disk_fs())
        .with_deploy_assignments(Arc::new(FileAssignmentStore::new(
            tddy_fs_testing::disk_fs(),
            data.path().join("deploy-assignments"),
        )));

    // When
    service
        .set_session_deploy_profiles(Request::direct(SetSessionDeployProfilesRequest {
            session_token: TEST_TOKEN.to_string(),
            daemon_instance_id: String::new(),
            session_id: "session-a".to_string(),
            profiles: vec![the_mac_ios_simulator()],
        }))
        .await
        .expect("the operator sets the session's profiles");
    let listed = service
        .list_session_deploy_profiles(Request::direct(ListSessionDeployProfilesRequest {
            session_token: TEST_TOKEN.to_string(),
            daemon_instance_id: String::new(),
            session_id: "session-a".to_string(),
        }))
        .await
        .expect("the operator lists the session's profiles")
        .into_inner()
        .profiles;
    let refused = service
        .set_session_deploy_profiles(Request::direct(SetSessionDeployProfilesRequest {
            session_token: TEST_TOKEN.to_string(),
            daemon_instance_id: String::new(),
            session_id: "../escape".to_string(),
            profiles: vec![the_mac_ios_simulator()],
        }))
        .await;

    // Then
    assert_eq!(listed, vec![the_mac_ios_simulator()]);
    assert_eq!(
        refused.expect_err("a path in the session id").code(),
        tddy_rpc::Code::InvalidArgument
    );
}
