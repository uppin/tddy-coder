//! The brokered as-user runner (`#supervised-host` 7/7): probes run a program as an OS user
//! and read its output, brokered through the supervisor when one supervises this daemon.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_spawn::brokered_user_runner::{BackendUserRunner, BrokeredUserRunner};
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
