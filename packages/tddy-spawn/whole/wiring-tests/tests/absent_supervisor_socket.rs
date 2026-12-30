//! A declared supervisor that is not there is an outage, dialled for real and reported as one.
//!
//! Feature docs: docs/ft/daemon/systemd-install.md

use std::sync::Arc;

use tddy_spawn::supervisor_client::connect_supervisor;
use tddy_spawn::supervisors_slot::install_supervisors;
use tddy_supervisor::SocketSupervisors;

#[tokio::test]
async fn fails_to_reach_a_declared_supervisor_whose_socket_is_absent() {
    // Given a host configured for a supervisor that is not running.
    let _ = install_supervisors(Arc::new(SocketSupervisors));
    let workspace = tempfile::tempdir().expect("create workspace");
    let missing_socket = workspace.path().join("tddy-supervisor.sock");

    // When
    let result = connect_supervisor(&missing_socket).await;

    // Then the daemon surfaces the outage. It must not silently fall back to spawning the
    // session itself, which would run it as the daemon user with no isolation.
    let error = result.expect_err("connecting to an absent supervisor should fail");
    assert!(
        error
            .to_string()
            .contains(&missing_socket.display().to_string()),
        "error should name the unreachable socket, got: {error}"
    );
}
