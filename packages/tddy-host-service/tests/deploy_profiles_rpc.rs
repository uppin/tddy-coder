//! The deployment profiles a daemon owns, over `HostService` (`#remote-deploy` 2/8).
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-profile-store.md

use std::sync::Arc;

use tddy_deploy::profile_store::FileProfileStore;
use tddy_host_service::test_util::{test_service, TEST_TOKEN};
use tddy_rpc::Request;
use tddy_service_interface::proto::host::{
    DeleteDeployProfileRequest, DeployProfile, DeployRunner, GetDeployProfileRequest, HostService,
    ListDeployProfilesRequest, PutDeployProfileRequest,
};
use tempfile::TempDir;

fn a_profile() -> DeployProfile {
    DeployProfile {
        id: "android-emu-dev-client".to_string(),
        name: "Android emulator — Expo dev client".to_string(),
        summary: String::new(),
        runner: DeployRunner::Script as i32,
        command: vec![
            "adb".to_string(),
            "install".to_string(),
            "-r".to_string(),
            "{{input.apk}}".to_string(),
        ],
        target_dir: "~/tddy-deploy/android".to_string(),
        environment: Default::default(),
        input_schema_json:
            r#"{"type":"object","properties":{"apk":{"type":"string","x-tddy-transfer":"file"}}}"#
                .to_string(),
        output_schema_json: String::new(),
    }
}

#[tokio::test]
async fn the_host_service_puts_lists_gets_and_deletes_a_profile() {
    // Given
    let data = TempDir::new().unwrap();
    let service_dir = TempDir::new().unwrap();
    let service = test_service(service_dir.path(), tddy_fs_testing::disk_fs())
        .with_deploy_profiles(Arc::new(FileProfileStore::new(
            tddy_fs_testing::disk_fs(),
            data.path().join("deploy-profiles"),
        )));

    // When
    let put = service
        .put_deploy_profile(Request::direct(PutDeployProfileRequest {
            session_token: TEST_TOKEN.to_string(),
            daemon_instance_id: String::new(),
            profile: Some(a_profile()),
        }))
        .await
        .expect("the operator writes a profile")
        .into_inner();
    let listed = service
        .list_deploy_profiles(Request::direct(ListDeployProfilesRequest {
            session_token: TEST_TOKEN.to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect("the operator lists the profiles")
        .into_inner()
        .profiles;
    let got = service
        .get_deploy_profile(Request::direct(GetDeployProfileRequest {
            session_token: TEST_TOKEN.to_string(),
            daemon_instance_id: String::new(),
            profile_id: "android-emu-dev-client".to_string(),
        }))
        .await
        .expect("the operator reads the profile")
        .into_inner()
        .profile;
    let deleted = service
        .delete_deploy_profile(Request::direct(DeleteDeployProfileRequest {
            session_token: TEST_TOKEN.to_string(),
            daemon_instance_id: String::new(),
            profile_id: "android-emu-dev-client".to_string(),
        }))
        .await
        .expect("the operator deletes the profile")
        .into_inner();

    // Then
    assert!(
        put.saved,
        "refused: {} {}",
        put.invalid_field, put.invalid_reason
    );
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, "android-emu-dev-client");
    assert_eq!(listed[0].invalid_reason, "");
    assert_eq!(got.map(|p| p.command), Some(a_profile().command));
    assert!(deleted.deleted);
    assert!(!data
        .path()
        .join("deploy-profiles/android-emu-dev-client.yaml")
        .exists());
}

#[tokio::test]
async fn a_refused_profile_answers_the_field_and_writes_nothing() {
    // Given
    let data = TempDir::new().unwrap();
    let service_dir = TempDir::new().unwrap();
    let service = test_service(service_dir.path(), tddy_fs_testing::disk_fs())
        .with_deploy_profiles(Arc::new(FileProfileStore::new(
            tddy_fs_testing::disk_fs(),
            data.path().join("deploy-profiles"),
        )));
    let mut profile = a_profile();
    profile.command.push("{{input.no_such_input}}".to_string());

    // When
    let put = service
        .put_deploy_profile(Request::direct(PutDeployProfileRequest {
            session_token: TEST_TOKEN.to_string(),
            daemon_instance_id: String::new(),
            profile: Some(profile),
        }))
        .await
        .expect("a refused profile is an answer, not an error")
        .into_inner();

    // Then
    assert!(!put.saved);
    assert_eq!(put.invalid_field, "command");
    assert!(!data.path().join("deploy-profiles").exists());
}
