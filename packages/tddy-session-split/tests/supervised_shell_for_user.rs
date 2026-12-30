//! `supervised_shell_for_user` over the injected [`UserShells`]: on a supervised host another OS
//! user's operations get that user's shell, and the daemon's own stay in-process.
//!
//! It installs the process-wide user shells, so it is the only test in this binary.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_remote_shell_api::api::{
    ExecOutput, ExecRequest, InteractiveCommand, RemoteShell, RemoteShellError, ShellAddress,
    StreamedExec,
};
use tddy_session_split::service_util::{set_user_shells, supervised_shell_for_user};
use tddy_spawn_api::api::user_shells::UserShells;

/// A shell that only says whose it is.
struct AddressedShell {
    os_user: String,
}

#[async_trait]
impl RemoteShell for AddressedShell {
    fn address(&self) -> ShellAddress {
        ShellAddress::new("os-user", self.os_user.clone())
    }

    async fn exec(&self, _request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        Err(RemoteShellError::Spawn("unused".to_string()))
    }

    async fn exec_streamed(&self, _command: &str) -> Result<StreamedExec, RemoteShellError> {
        Err(RemoteShellError::Spawn("unused".to_string()))
    }

    fn interactive(&self, command: &str) -> InteractiveCommand {
        unreachable!("no terminal is opened here: {command}")
    }
}

/// The user shells of a supervised host.
#[derive(Debug)]
struct SupervisedShells;

impl UserShells for SupervisedShells {
    fn is_supervised(&self) -> bool {
        true
    }

    fn shell_for(&self, os_user: &str, _agent_socket: Option<PathBuf>) -> Arc<dyn RemoteShell> {
        Arc::new(AddressedShell {
            os_user: os_user.to_string(),
        })
    }
}

#[test]
fn a_supervised_host_opens_a_shell_for_another_user_and_none_for_its_own() {
    // Given a daemon whose host is supervised
    set_user_shells(Arc::new(SupervisedShells));
    let fs = tddy_fs_testing::disk_fs();
    let own_user = std::env::var("USER").expect("USER must be set to run this test");

    // When a shell is asked for another user, and for the daemon's own
    let theirs = supervised_shell_for_user(&fs, "someone-else").map(|shell| shell.address());
    let own = supervised_shell_for_user(&fs, &own_user).map(|shell| shell.address());

    // Then only the other user gets one, addressed to them
    assert_eq!(
        (theirs, own),
        (Some(ShellAddress::new("os-user", "someone-else")), None)
    );
}
