//! Acceptance tests: exec-catalog tools run over OpenSSH's transport (`SshShell`).
//!
//! A set alias is OpenSSH (`BatchMode=yes`) on that Host — a failure is the result, never a local
//! read. The in-memory double of the port drives the rest of the exec catalog's remote tests, in
//! `tddy-tool-engine`.

use std::sync::Arc;

use tddy_remote_shell::SshShell;

use tddy_task_contract::MemTasks;
use tddy_testing_commons::remote_target::write_executable;
use tddy_tool_engine::{execute_tool_on_shell, RemoteShell};

fn registry() -> MemTasks {
    MemTasks::new()
}

/// The worktree of the session on the `buildbox` target.
const TARGET_WORKTREE: &str = "/home/dev/repo/.worktrees/sess";

/// The `buildbox` target, for as long as it lives: a stand-in OpenSSH client that runs the command
/// it is sent on this host, with every `/home/dev` path mapped under a directory of its own.
struct StandInBuildbox {
    dir: tempfile::TempDir,
}

impl StandInBuildbox {
    fn whose_worktree_holds(name: &str, contents: &str) -> Self {
        let dir = tempfile::tempdir().expect("a directory standing for the target");
        let root = dir.path().display().to_string();
        let worktree = dir.path().join(TARGET_WORKTREE.trim_start_matches('/'));
        std::fs::create_dir_all(&worktree).expect("the target's worktree");
        std::fs::write(worktree.join(name), contents).expect("a file on the target");
        write_executable(
            &dir.path().join("ssh"),
            &format!(
                "#!/bin/sh\nfor command; do :; done\n\
                 exec /bin/sh -c \"$(printf '%s' \"$command\" | sed 's#/home/dev#{root}/home/dev#g')\"\n"
            ),
        );
        Self { dir }
    }

    /// The exec catalog's shell on the session's worktree there, reached over OpenSSH's port.
    fn shell(&self) -> RemoteShell {
        let ssh = SshShell::through(self.dir.path().join("ssh"), "buildbox");
        RemoteShell::over(Arc::new(ssh), TARGET_WORKTREE)
    }
}

#[tokio::test]
async fn read_over_remote_shell_returns_the_file_written_on_the_target() {
    // Given — a RemoteShell aimed at a Host alias whose worktree holds hello.txt
    let buildbox = StandInBuildbox::whose_worktree_holds("hello.txt", "from-the-target");
    let shell = buildbox.shell();
    let registry = registry();

    // When
    let outcome = execute_tool_on_shell(
        &tddy_fs_testing::DiskFs,
        &shell,
        "Read",
        r#"{"path":"hello.txt"}"#,
        &registry,
        "ssh-exec-session",
    )
    .await;

    // Then — the bytes come from the SSH target, not this host
    assert!(
        !outcome.is_error,
        "Read over RemoteShell must succeed; got: {}",
        outcome.error_message
    );
    let parsed: serde_json::Value = serde_json::from_str(&outcome.result_json).expect("json");
    assert_eq!(
        parsed.get("content").and_then(|v| v.as_str()),
        Some("from-the-target"),
        "Read must return the remote file; got: {}",
        outcome.result_json
    );
}

#[tokio::test]
async fn ssh_failure_is_an_error_not_a_local_read() {
    // Given — a file on this host that must not leak through a failed ssh
    let tmp = tempfile::tempdir().expect("tempdir");
    std::fs::write(tmp.path().join("secret.txt"), "LOCAL_SECRET").expect("write");
    let shell = RemoteShell::over(
        Arc::new(SshShell::new("no-such-host-tddy-exec")),
        tmp.path().to_string_lossy().into_owned(),
    );
    let registry = registry();

    // When
    let outcome = execute_tool_on_shell(
        &tddy_fs_testing::DiskFs,
        &shell,
        "Read",
        r#"{"path":"secret.txt"}"#,
        &registry,
        "ssh-fail-session",
    )
    .await;

    // Then — BatchMode failure is the result; the local bytes are not
    assert!(outcome.is_error, "failed ssh must be an error outcome");
    assert!(
        !outcome.result_json.contains("LOCAL_SECRET"),
        "failed ssh must not return the local file; got: {}",
        outcome.result_json
    );
    assert!(
        !outcome.error_message.contains("LOCAL_SECRET"),
        "failed ssh must not echo the local file; got: {}",
        outcome.error_message
    );
    let looks_like_ssh = outcome.error_message.contains("ssh")
        || outcome.error_message.contains("BatchMode")
        || outcome.error_message.contains("Could not resolve")
        || outcome.error_message.contains("Connection refused")
        || outcome.error_message.contains("Permission denied");
    assert!(
        looks_like_ssh,
        "error must be an OpenSSH failure, not a local fallback; got: {}",
        outcome.error_message
    );
}
