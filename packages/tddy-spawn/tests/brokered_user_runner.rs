//! The brokered as-user runner (`#supervised-host` 7/7): probes run a program as an OS user
//! and read its output, brokered through the supervisor when one supervises this daemon.

use std::path::Path;
use std::process::Command;

use tddy_spawn::brokered_user_runner::{BackendUserRunner, BrokeredUserRunner};
use tddy_spawn::supervisor_client::SpawnBackendChoice;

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
    let runner = BackendUserRunner::new(SpawnBackendChoice::ForkedWorker);
    let user = current_os_user();

    // When it runs `id -un`
    let output = runner
        .run_as_user(&user, Path::new("/bin/sh"), &["-c".into(), "printf hello".into()])
        .await
        .expect("the run happens");

    // Then the program's stdout and exit come back
    assert_eq!(output.status, 0);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "hello");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_supervised_run_that_the_supervisor_refuses_fails_readably() {
    // Given a supervised runner whose supervisor socket does not exist
    let runner = BackendUserRunner::new(SpawnBackendChoice::Supervisor {
        socket_path: "/nonexistent/tddy-supervisor.sock".into(),
    });

    // When it is asked to run as another user, Then the refusal names the supervisor —
    // never a silent run as this process's own user
    let error = runner
        .run_as_user(
            "tddy-no-such-user",
            Path::new("/bin/sh"),
            &["-c".into(), "true".into()],
        )
        .await
        .expect_err("an unreachable supervisor fails the run");
    assert!(
        error.contains("supervisor"),
        "the refusal names the supervisor: {error}"
    );
}
