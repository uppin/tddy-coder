//! A host grants a session the use of its deployment profiles (`#remote-deploy` 1/8).
//!
//! The host that owns a profile keeps the grants: one grant covers one session and one profile,
//! records who granted it, survives a restart and is revoked at once. Grants are made, listed and
//! revoked over `HostService`.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-cross-host-approval.md

use std::sync::Arc;

use tddy_host_service::deploy_grants::{DeployGrantStore, DeployGrants, GrantRequest, GrantedBy};
use tddy_host_service::test_util::{test_service, TEST_TOKEN, TEST_USER};
use tddy_rpc::Request;
use tddy_service_interface::proto::host::{
    GrantDeployProfileRequest, HostService, ListCrossHostGrantsRequest, RevokeCrossHostGrantRequest,
};
use tempfile::TempDir;

/// The Linux host a requesting session runs on.
const UDOO: &str = "udoo-instance";
/// A profile on this host (the Mac).
const IOS_SIM: &str = "ios-sim-dev-client";
/// Another profile on this host.
const ANDROID_EMU: &str = "android-emu-dev-client";

/// A host holding grants in a temporary tddy data dir.
struct AHost {
    grants: Arc<DeployGrantStore>,
    dir: TempDir,
}

fn a_host() -> AHost {
    let dir = TempDir::new().unwrap();
    let grants = Arc::new(
        DeployGrantStore::open(dir.path().join("deploy-grants.json"))
            .expect("an empty data dir opens"),
    );
    AHost { grants, dir }
}

impl AHost {
    /// The same grants file, opened by a freshly started host.
    fn restarted(&self) -> DeployGrantStore {
        DeployGrantStore::open(self.dir.path().join("deploy-grants.json"))
            .expect("the persisted grants open")
    }

    /// The operator assigns `profile` to `session` on the Linux host.
    fn operator_grants(&self, session: &str, profile: &str) -> String {
        self.grants
            .grant(a_grant_request(session, profile, GrantedBy::Operator))
            .expect("the grant is persisted")
            .grant_id
    }

    fn covers(&self, session: &str, profile: &str) -> bool {
        self.grants.covers(session, UDOO, profile).is_some()
    }
}

fn a_grant_request(session: &str, profile: &str, granted_by: GrantedBy) -> GrantRequest {
    GrantRequest {
        issued_for: TEST_USER.to_string(),
        requesting_session_id: session.to_string(),
        requesting_daemon_instance_id: UDOO.to_string(),
        project_id: "expo-app".to_string(),
        profile_id: profile.to_string(),
        granted_by,
    }
}

#[test]
fn a_grant_covers_its_session_and_profile() {
    // Given
    let host = a_host();

    // When
    host.operator_grants("session-1", IOS_SIM);

    // Then
    let grant = host
        .grants
        .covers("session-1", UDOO, IOS_SIM)
        .expect("the grant covers its session and profile");
    assert_eq!(grant.profile_id, IOS_SIM);
    assert_eq!(grant.requesting_session_id, "session-1");
    assert_eq!(grant.project_id, "expo-app");
}

#[test]
fn no_grant_covers_nothing() {
    // Given
    let host = a_host();

    // Then
    assert!(!host.covers("session-1", IOS_SIM));
}

#[test]
fn a_grant_does_not_cover_another_session() {
    // Given
    let host = a_host();

    // When
    host.operator_grants("session-1", IOS_SIM);

    // Then
    assert!(!host.covers("session-2", IOS_SIM));
    assert!(
        host.grants
            .covers("session-1", "another-instance", IOS_SIM)
            .is_none(),
        "a session id on another host is another session"
    );
}

#[test]
fn a_grant_for_one_profile_does_not_cover_another_profile() {
    // Given
    let host = a_host();

    // When
    host.operator_grants("session-1", IOS_SIM);

    // Then
    assert!(!host.covers("session-1", ANDROID_EMU));
}

#[test]
fn a_grant_records_who_granted_it() {
    // Given
    let host = a_host();

    // When
    host.operator_grants("session-1", IOS_SIM);
    host.grants
        .grant(a_grant_request(
            "session-2",
            IOS_SIM,
            GrantedBy::OrchestratorSession("orchestrator-1".to_string()),
        ))
        .expect("the grant is persisted");

    // Then
    let by = |session: &str| {
        host.grants
            .covers(session, UDOO, IOS_SIM)
            .unwrap()
            .granted_by
    };
    assert_eq!(by("session-1"), GrantedBy::Operator);
    assert_eq!(
        by("session-2"),
        GrantedBy::OrchestratorSession("orchestrator-1".to_string())
    );
}

#[test]
fn granting_a_held_grant_again_keeps_the_one_grant() {
    // Given
    let host = a_host();
    let first = host.operator_grants("session-1", IOS_SIM);

    // When
    let second = host.operator_grants("session-1", IOS_SIM);

    // Then
    assert_eq!(first, second);
    assert_eq!(host.grants.grants(TEST_USER).len(), 1);
}

#[test]
fn a_revoked_grant_no_longer_covers() {
    // Given
    let host = a_host();
    let grant_id = host.operator_grants("session-1", IOS_SIM);

    // When
    let revoked = host
        .grants
        .revoke(TEST_USER, &grant_id)
        .expect("the revoke is persisted");

    // Then
    assert!(revoked);
    assert!(!host.covers("session-1", IOS_SIM));
    assert!(
        !host
            .grants
            .revoke(TEST_USER, &grant_id)
            .expect("a second revoke reads the store"),
        "a grant is revoked once"
    );
}

#[test]
fn grants_survive_a_daemon_restart() {
    // Given
    let host = a_host();
    host.operator_grants("session-1", IOS_SIM);
    let revoked = host.operator_grants("session-2", IOS_SIM);
    host.grants.revoke(TEST_USER, &revoked).unwrap();

    // When
    let restarted = host.restarted();

    // Then
    assert!(restarted.covers("session-1", UDOO, IOS_SIM).is_some());
    assert!(
        restarted.covers("session-2", UDOO, IOS_SIM).is_none(),
        "a revoke is persisted too"
    );
}

#[test]
fn a_grants_file_that_cannot_be_parsed_is_an_error_not_an_empty_store() {
    // Given
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("deploy-grants.json");
    std::fs::write(&file, "{ not json").unwrap();

    // When
    let opened = DeployGrantStore::open(file);

    // Then
    assert!(
        opened.is_err(),
        "a corrupt store must not read as no grants"
    );
}

#[tokio::test]
async fn the_host_service_grants_lists_and_revokes() {
    // Given
    let host = a_host();
    let service_dir = TempDir::new().unwrap();
    let service = test_service(service_dir.path(), tddy_fs_testing::disk_fs())
        .with_deploy_grants(host.grants.clone());

    // When
    let granted = service
        .grant_deploy_profile(Request::direct(GrantDeployProfileRequest {
            session_token: TEST_TOKEN.to_string(),
            daemon_instance_id: String::new(),
            requesting_session_id: "session-1".to_string(),
            requesting_daemon_instance_id: UDOO.to_string(),
            project_id: "expo-app".to_string(),
            profile_id: IOS_SIM.to_string(),
        }))
        .await
        .expect("the operator grants the profile")
        .into_inner()
        .grant
        .expect("the grant is returned");
    let listed = service
        .list_cross_host_grants(Request::direct(ListCrossHostGrantsRequest {
            session_token: TEST_TOKEN.to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect("the operator lists their grants")
        .into_inner()
        .grants;
    let revoked = service
        .revoke_cross_host_grant(Request::direct(RevokeCrossHostGrantRequest {
            session_token: TEST_TOKEN.to_string(),
            daemon_instance_id: String::new(),
            grant_id: granted.grant_id.clone(),
        }))
        .await
        .expect("the operator revokes their grant")
        .into_inner();

    // Then
    assert_eq!(granted.profile_id, IOS_SIM);
    assert_eq!(
        granted.granted_by_session_id, "",
        "the operator's grant names no orchestrator session"
    );
    assert_eq!(listed, vec![granted]);
    assert!(revoked.revoked);
    assert!(host.grants.grants(TEST_USER).is_empty());
}
