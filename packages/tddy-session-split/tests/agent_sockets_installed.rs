//! `git_remote_ssh_env_for` over the installed [`AgentSocketResolver`]: a daemon-run git operation
//! reaches its remote through the agent the lookup names.
//!
//! It installs the process-wide lookup, so it is the only test in this binary.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_host_service_api::api::agent_sockets::AgentSocketResolver;
use tddy_session_split::service_util::{git_remote_ssh_env_for, set_agent_sockets};

/// Every user's agent listens on a socket named after them.
struct ASocketPerUser;

impl AgentSocketResolver for ASocketPerUser {
    fn socket_for(&self, os_user: &str) -> Result<Option<PathBuf>, String> {
        Ok(Some(PathBuf::from(format!("/run/agents/{os_user}"))))
    }
}

#[test]
fn a_git_operation_carries_the_socket_the_installed_lookup_names() {
    // Given a daemon that installed its lookup
    set_agent_sockets(Arc::new(ASocketPerUser));

    // When the ssh environment of a user's git is asked for
    let env = git_remote_ssh_env_for("ada");

    // Then it carries that user's agent socket
    assert_eq!(env.agent_socket(), Some(Path::new("/run/agents/ada")));
}
