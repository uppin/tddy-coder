//! The brokered as-user runner (`#supervised-host` 7/7): probes run a program as an OS user
//! and read its output, brokered through the supervisor when one supervises this daemon.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_spawn::api::user_processes::{UserProcesses, UserRunRefused};
use tddy_spawn::api::user_terminals::{UserTerminalRequest, UserTerminals};
use tddy_spawn::brokered_user_runner::BackendUserRunner;
use tddy_spawn::supervisor_client::SpawnBackendChoice;
use tddy_spawn::supervisor_pty::SupervisorTerminals;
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
async fn a_brokered_run_returns_the_programs_stdout_and_exit() {
    // Given an unsupervised runner asked to run a program as this process's own user
    let runner =
        BackendUserRunner::new(SpawnBackendChoice::ForkedWorker, tddy_fs_testing::disk_fs());
    let user = current_os_user();

    // When it runs `id -un`
    let output = runner
        .run_as_user(
            &user,
            Path::new("/bin/sh"),
            &["-c".into(), "printf hello".into()],
        )
        .await
        .expect("the run happens");

    // Then the program's stdout and exit come back
    assert_eq!(output.status, 0);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "hello");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_supervised_run_that_the_supervisor_refuses_fails_readably() {
    // Given a supervised runner whose supervisor does not answer
    let _ = install_supervisors(Arc::new(NoSupervisorAnswers));
    let runner = BackendUserRunner::new(
        SpawnBackendChoice::Supervisor {
            socket_path: "/nonexistent/tddy-supervisor.sock".into(),
        },
        tddy_fs_testing::disk_fs(),
    );

    // When it is asked to run as another user, Then the refusal names the supervisor —
    // never a silent run as this process's own user
    let error = runner
        .run_as_user("root", Path::new("/bin/sh"), &["-c".into(), "true".into()])
        .await
        .expect_err("an unreachable supervisor fails the run");
    assert!(
        error.contains("supervisor"),
        "the refusal names the supervisor: {error}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_brokered_run_returns_the_programs_stderr_alongside_stdout() {
    // Given an unsupervised runner asked to run a command that writes to both stdout and stderr
    let runner =
        BackendUserRunner::new(SpawnBackendChoice::ForkedWorker, tddy_fs_testing::disk_fs());
    let user = current_os_user();

    // When it runs a shell command emitting both streams
    let output = runner
        .run_as_user(
            &user,
            Path::new("/bin/sh"),
            &[
                "-c".into(),
                "printf 'from-stdout'; printf 'from-stderr' >&2".into(),
            ],
        )
        .await
        .expect("the run happens");

    // Then both stdout and stderr are captured on `UserRunOutput`
    assert_eq!(output.status, 0);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "from-stdout");
    assert_eq!(String::from_utf8_lossy(&output.stderr), "from-stderr");
}

/// The runner of an unsupervised host.
fn an_unsupervised_runner() -> BackendUserRunner {
    BackendUserRunner::new(SpawnBackendChoice::ForkedWorker, tddy_fs_testing::disk_fs())
}

#[test]
fn a_run_from_this_process_hands_back_the_programs_exit_and_both_streams() {
    // Given an unsupervised runner and this process's own user
    let runner = an_unsupervised_runner();
    let user = current_os_user();
    let script = "printf from-stdout; printf from-stderr >&2; exit 3".to_string();

    // When
    let run = runner
        .run_output_as_user(&user, Path::new("/bin/sh"), &["-c".into(), script])
        .expect("the run is prepared");

    // Then
    let output = run.result.expect("the program starts");
    assert_eq!(
        (output.status.code(), output.stdout, output.stderr),
        (Some(3), b"from-stdout".to_vec(), b"from-stderr".to_vec())
    );
}

#[test]
fn a_user_this_process_may_not_become_is_refused_as_such() {
    // Given a process that is not root, which therefore may not become root
    if current_os_user() == "root" {
        return;
    }

    // When
    let refused = an_unsupervised_runner()
        .run_output_as_user("root", Path::new("/bin/true"), &[])
        .err();

    // Then
    assert!(
        matches!(refused, Some(UserRunRefused::CannotBecomeUser(_))),
        "{refused:?}"
    );
}

#[test]
fn a_user_this_host_does_not_have_leaves_the_run_unprepared() {
    // When
    let refused = an_unsupervised_runner()
        .run_output_as_user("tddy-no-such-user", Path::new("/bin/true"), &[])
        .err();

    // Then
    assert!(
        matches!(refused, Some(UserRunRefused::NotPrepared(_))),
        "{refused:?}"
    );
}

#[test]
fn a_program_that_is_not_there_is_reported_as_not_started() {
    // Given
    let user = current_os_user();

    // When
    let run = an_unsupervised_runner()
        .run_output_as_user(&user, Path::new("/nonexistent/program"), &[])
        .expect("the run is prepared");

    // Then
    assert!(run.result.is_err(), "the program did not start");
}

#[tokio::test]
async fn an_unsupervised_host_opens_no_terminal_for_another_user() {
    // Given the terminals of an unsupervised host
    let terminals =
        SupervisorTerminals::new(SpawnBackendChoice::ForkedWorker, tddy_fs_testing::disk_fs());

    // When a terminal is asked for
    let opened = terminals
        .open(UserTerminalRequest {
            os_user: "ada".to_string(),
            argv: vec!["/bin/sh".to_string()],
            env: Default::default(),
            working_dir: None,
            rows: 24,
            cols: 80,
        })
        .await;

    // Then it is refused
    assert!(opened.is_err(), "no terminal without a supervisor");
}
