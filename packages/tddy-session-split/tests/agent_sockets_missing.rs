//! With no ssh-agent lookup installed, [`InstalledAgentSockets`] refuses by name and a git
//! operation runs with the ambient environment.
//!
//! A binary of its own, because the lookup's slot belongs to the process.

use tddy_host_service_api::api::agent_sockets::AgentSocketResolver;
use tddy_session_split::service_util::{git_remote_ssh_env_for, InstalledAgentSockets};

#[test]
fn a_process_with_no_lookup_refuses_and_leaves_git_ambient() {
    // Given a process that installed no lookup

    // When a user's agent socket, and the ssh environment of their git, are asked for
    let socket = InstalledAgentSockets.socket_for("ada");
    let env = git_remote_ssh_env_for("ada");

    // Then the lookup says what is missing, and git is left with the ambient environment
    assert_eq!(
        (socket, env.agent_socket()),
        (
            Err("no ssh-agent lookup is installed in this process".to_string()),
            None
        )
    );
}
