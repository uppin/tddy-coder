//! The daemon host, as a session's OS user, is a remote shell like any target (`#key-unlock` 1/7).
//!
//! The key loader checks and loads a host key through it, so it is held to the same contract a
//! target's transport is. Run as the current OS user, so no privilege change is involved and the
//! suite needs no root.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_remote_shell::{ExecRequest, RemoteShell};
use tddy_remote_shell_testing::contract::assert_behaves_like_a_remote_shell;
use tddy_spawn::os_user_shell::OsUserShell;
use tddy_spawn::supervisor_client::SpawnBackendChoice;
use tddy_spawn::supervisors_slot::install_supervisors;
use tddy_supervisor_api::api::calls::{SupervisorCalls, Supervisors};
use tddy_supervisor_api::api::error::SupervisorError;

/// No supervisor answers: each attempt to reach one is refused, naming the path it was given.
struct NoSupervisorAnswers;

#[async_trait]
impl Supervisors for NoSupervisorAnswers {
    async fn connect(
        &self,
        socket_path: &Path,
    ) -> Result<Box<dyn SupervisorCalls>, SupervisorError> {
        Err(SupervisorError::Unavailable {
            message: socket_path.display().to_string(),
        })
    }
}

fn a_process_whose_supervisor_never_answers() {
    let _ = install_supervisors(Arc::new(NoSupervisorAnswers));
}

fn current_os_user() -> String {
    let out = Command::new("id")
        .arg("-un")
        .output()
        .expect("`id -un` runs");
    String::from_utf8(out.stdout)
        .expect("a user name is UTF-8")
        .trim()
        .to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_os_user_shell_runs_as_the_session_user_on_the_forked_worker() {
    // Given the session's OS user, spawned for without a supervisor
    let user = current_os_user();
    let shell = OsUserShell::new(
        &user,
        SpawnBackendChoice::ForkedWorker,
        tddy_fs_testing::disk_fs(),
    );
    let scratch = tempfile::tempdir().expect("a scratch directory");

    // When it is put through the remote-shell contract, and asked who it runs as
    assert_behaves_like_a_remote_shell(&shell, &scratch.path().display().to_string()).await;
    let whoami = shell
        .exec(ExecRequest::new("id -un"))
        .await
        .expect("the shell runs a command");

    // Then it behaves like any remote shell, as that user
    assert_eq!(String::from_utf8_lossy(&whoami.stdout).trim(), user);
}

#[tokio::test(flavor = "multi_thread")]
async fn its_commands_see_the_agent_socket_it_was_given() {
    // Given a shell told where the user's agent is
    let shell = OsUserShell::new(
        current_os_user(),
        SpawnBackendChoice::ForkedWorker,
        tddy_fs_testing::disk_fs(),
    )
    .with_agent_socket("/tmp/tddy-test-agent.sock");

    // When a command reads its environment
    let seen = shell
        .exec(ExecRequest::new("printf '%s' \"$SSH_AUTH_SOCK\""))
        .await
        .expect("the shell runs a command");

    // Then it sees that socket
    assert_eq!(
        String::from_utf8_lossy(&seen.stdout),
        "/tmp/tddy-test-agent.sock"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_same_user_shell_under_a_supervisor_backend_runs_without_the_supervisor() {
    // Given a supervisor backend naming a socket that does not exist, as this process's own user
    let user = current_os_user();
    let shell = OsUserShell::new(
        &user,
        SpawnBackendChoice::Supervisor {
            socket_path: "/nonexistent/tddy-supervisor.sock".into(),
        },
        tddy_fs_testing::disk_fs(),
    );

    // When a command runs
    let whoami = shell
        .exec(ExecRequest::new("id -un"))
        .await
        .expect("a same-user command runs locally, never dialling the supervisor");

    // Then it runs as that user, with the forked path's stderr carried
    assert_eq!(String::from_utf8_lossy(&whoami.stdout).trim(), user);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_other_user_shell_under_a_supervisor_backend_still_relays() {
    // Given a user this process is not, under a supervisor backend with no socket to reach
    a_process_whose_supervisor_never_answers();
    let shell = OsUserShell::new(
        "root",
        SpawnBackendChoice::Supervisor {
            socket_path: "/nonexistent/tddy-supervisor.sock".into(),
        },
        tddy_fs_testing::disk_fs(),
    );

    // When a command runs, Then it fails naming the supervisor — no silent local downgrade
    let error = shell
        .exec(ExecRequest::new("id -un"))
        .await
        .expect_err("another user's command must relay, and the relay must fail readably");
    assert!(
        error.to_string().contains("tddy-supervisor"),
        "the refusal names the supervisor: {error}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_other_user_shell_under_a_supervisor_backend_dials_the_supervisor_socket_rather_than_failing_with_cannot_become_user(
) {
    // Given a user this process is not, under a supervisor backend naming a specific socket path
    a_process_whose_supervisor_never_answers();
    let missing_socket = "/nonexistent/tddy-supervisor-relayed-io.sock";
    let shell = OsUserShell::new(
        "root",
        SpawnBackendChoice::Supervisor {
            socket_path: missing_socket.into(),
        },
        tddy_fs_testing::disk_fs(),
    );

    // When a command runs
    let error = shell
        .exec(ExecRequest::new("id -un"))
        .await
        .expect_err("dialling a missing supervisor socket must fail");
    let message = error.to_string();

    // Then the shell actually attempted to dial the supervisor socket instead of aborting early
    // with `CannotBecomeUser` ("only root can switch users")
    assert!(
        message.contains(missing_socket),
        "expected refusal to name the supervisor socket `{missing_socket}`, got: {message}"
    );
    assert!(
        !message.contains("only root can switch users"),
        "cross-user supervised shell must not fail with CannotBecomeUser: {message}"
    );
}

#[test]
fn a_relayed_os_user_shell_sets_path_for_the_target_user() {
    // Given a shell targeting the current user under a supervisor backend
    let user = current_os_user();
    let home = tddy_daemon_kernel_privilege::home_dir_for_user(&user)
        .expect("current user has a home directory");
    let shell = OsUserShell::new(
        &user,
        SpawnBackendChoice::Supervisor {
            socket_path: "/run/tddy-supervisor.sock".into(),
        },
        tddy_fs_testing::disk_fs(),
    );

    // When it computes the relayed environment
    let env = shell
        .relayed_env_for_user()
        .expect("relayed env resolves for current user");

    // Then PATH is populated with both the user's ~/.local/bin and standard system directories
    let path = env
        .get("PATH")
        .expect("relayed environment must include PATH");
    let local_bin = home.join(".local/bin").display().to_string();
    assert!(
        path.split(':').any(|entry| entry == local_bin),
        "expected PATH `{path}` to include `{local_bin}`"
    );
    assert!(
        path.split(':').any(|entry| entry == "/usr/bin"),
        "expected PATH `{path}` to include `/usr/bin`"
    );
}
