//! A session's host records which deployment profiles the session may use (`#remote-deploy` 4/8).
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2027-01-02-remote-deploy-session-assignment.md

use std::io;
use std::path::PathBuf;

use tddy_deploy::api::{AssignmentStore, SessionProfileRef};
use tddy_deploy::assignment_store::FileAssignmentStore;
use tempfile::TempDir;

/// A session host's data dir with an assignment store over its `deploy-assignments/`.
struct ASessionHost {
    data: TempDir,
}

fn a_session_host() -> ASessionHost {
    ASessionHost {
        data: TempDir::new().unwrap(),
    }
}

impl ASessionHost {
    fn assignments_dir(&self) -> PathBuf {
        self.data.path().join("deploy-assignments")
    }

    /// A store as a freshly started daemon opens it.
    fn store(&self) -> FileAssignmentStore {
        FileAssignmentStore::new(tddy_fs_testing::disk_fs(), self.assignments_dir())
    }
}

fn the_mac_ios_simulator() -> SessionProfileRef {
    SessionProfileRef {
        daemon_instance_id: "mantas-mac".to_string(),
        profile_id: "ios-sim-dev-client".to_string(),
        grant_id: "grant-1".to_string(),
    }
}

fn the_udoo_server_code() -> SessionProfileRef {
    SessionProfileRef {
        daemon_instance_id: "udoo-instance".to_string(),
        profile_id: "server-code".to_string(),
        grant_id: "grant-2".to_string(),
    }
}

#[test]
fn a_sessions_assignments_are_stored_and_listed() {
    // Given
    let host = a_session_host();
    let store = host.store();

    // When
    store
        .set(
            "session-a",
            vec![the_mac_ios_simulator(), the_udoo_server_code()],
        )
        .unwrap();

    // Then
    assert_eq!(
        store.assignments("session-a").unwrap(),
        vec![the_mac_ios_simulator(), the_udoo_server_code()]
    );
    assert_eq!(
        store.assignments("session-b").unwrap(),
        Vec::<SessionProfileRef>::new(),
        "another session has none"
    );
}

#[test]
fn assignments_survive_a_new_store() {
    // Given
    let host = a_session_host();
    host.store()
        .set("session-a", vec![the_mac_ios_simulator()])
        .unwrap();

    // When
    let reopened = host.store();

    // Then
    assert_eq!(
        reopened.assignments("session-a").unwrap(),
        vec![the_mac_ios_simulator()]
    );
}

#[test]
fn setting_assignments_replaces_the_previous_list() {
    // Given
    let host = a_session_host();
    let store = host.store();
    store
        .set(
            "session-a",
            vec![the_mac_ios_simulator(), the_udoo_server_code()],
        )
        .unwrap();

    // When
    store
        .set("session-a", vec![the_udoo_server_code()])
        .unwrap();
    store
        .set("session-b", vec![the_mac_ios_simulator()])
        .unwrap();
    store.set("session-b", Vec::new()).unwrap();

    // Then
    assert_eq!(
        store.assignments("session-a").unwrap(),
        vec![the_udoo_server_code()]
    );
    assert_eq!(
        store.assignments("session-b").unwrap(),
        Vec::<SessionProfileRef>::new()
    );
    assert!(
        !host.assignments_dir().join("session-b.yaml").exists(),
        "an empty list leaves no file behind"
    );
}

#[test]
fn a_session_id_that_is_not_a_plain_name_is_refused() {
    // Given
    let host = a_session_host();
    let store = host.store();

    // When
    let refused = store.set("../escape", vec![the_mac_ios_simulator()]);

    // Then
    assert_eq!(
        refused.expect_err("a path in the session id").kind(),
        io::ErrorKind::InvalidInput
    );
    assert!(!host.data.path().join("escape.yaml").exists());
}
