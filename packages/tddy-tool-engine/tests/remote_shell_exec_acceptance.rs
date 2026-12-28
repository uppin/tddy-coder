//! Acceptance tests: exec-catalog tools run through LocalShell or RemoteShell.
//!
//! Empty `ssh_config_host` is today's host filesystem. A set alias is OpenSSH (`BatchMode=yes`)
//! on that Host — a failure is the result, never a local read.
//!
//! A set alias runs through the `RemoteShell` port (`SshShell`); the port's in-memory
//! double drives the acceptance tests below.

use std::sync::Arc;

use tddy_remote_shell::SshShell;
use tddy_remote_shell_testing::InMemoryShell;
use tddy_task::TaskRegistry;
use tddy_testing_commons::remote_target::write_executable;
use tddy_tool_engine::{
    execute_tool_on_shell, session_shell, LocalShell, RemoteShell, Shell, ShellKind,
};

fn registry() -> TaskRegistry {
    TaskRegistry::new()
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
async fn empty_ssh_config_host_keeps_local_execute_tool() {
    // Given — no alias, and a file only on this host
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().to_path_buf();
    std::fs::write(root.join("hello.txt"), "local-only").expect("write");
    let shell = session_shell(tddy_fs_testing::disk_fs(), root, "");
    let registry = registry();

    // When
    let outcome = execute_tool_on_shell(
        &tddy_fs_testing::DiskFs,
        shell.as_ref(),
        "Read",
        r#"{"path":"hello.txt"}"#,
        &registry,
        "local-session",
    )
    .await;

    // Then — LocalShell, never ssh
    assert_eq!(shell.kind(), ShellKind::Local);
    assert!(
        !outcome.is_error,
        "empty alias must keep local Read; got: {}",
        outcome.error_message
    );
    let parsed: serde_json::Value = serde_json::from_str(&outcome.result_json).expect("json");
    assert_eq!(
        parsed.get("content").and_then(|v| v.as_str()),
        Some("local-only")
    );
}

#[tokio::test]
async fn ssh_failure_is_an_error_not_a_local_read() {
    // Given — a file on this host that must not leak through a failed ssh
    let tmp = tempfile::tempdir().expect("tempdir");
    std::fs::write(tmp.path().join("secret.txt"), "LOCAL_SECRET").expect("write");
    let shell = RemoteShell::new(
        "no-such-host-tddy-exec",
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

#[tokio::test]
async fn local_shell_read_is_contained_against_the_worktree_root() {
    // Given
    let tmp = tempfile::tempdir().expect("tempdir");
    std::fs::write(tmp.path().join("ok.txt"), "inside").expect("write");
    let shell = LocalShell::with_fs(tmp.path().to_path_buf(), tddy_fs_testing::disk_fs());

    // When
    let contents = shell.read_to_string("ok.txt").await.expect("in-tree read");

    // Then
    assert_eq!(contents, "inside");
}

#[test]
fn session_shell_picks_remote_when_an_alias_is_set() {
    // Given / When
    let tmp = tempfile::tempdir().expect("tempdir");
    let shell = session_shell(
        tddy_fs_testing::disk_fs(),
        tmp.path().to_path_buf(),
        "buildbox",
    );

    // Then
    assert_eq!(shell.kind(), ShellKind::Remote);
    assert_eq!(shell.root(), tmp.path().to_string_lossy());
}

#[tokio::test]
async fn a_shell_tool_on_an_ssh_checkout_runs_through_the_remote_shell_port() {
    // Given — an exec catalog over a remote-shell port whose target answers the command
    let port = tddy_remote_shell_testing::InMemoryShell::new("buildbox");
    port.answers(
        "cd '/home/dev/repo/.worktrees/sess' && echo hi",
        tddy_remote_shell::ExecOutput::succeeded("hi\n"),
    );
    let shell = RemoteShell::over(Arc::new(port.clone()), "/home/dev/repo/.worktrees/sess");
    let registry = registry();

    // When
    let outcome = execute_tool_on_shell(
        &tddy_fs_testing::DiskFs,
        &shell,
        "Shell",
        r#"{"command":"echo hi"}"#,
        &registry,
        "ssh-exec-session",
    )
    .await;

    // Then — the tool's result is what the port's target answered, and the command ran there once
    assert!(
        !outcome.is_error,
        "Shell over the port must succeed; got: {}",
        outcome.error_message
    );
    let parsed: serde_json::Value = serde_json::from_str(&outcome.result_json).expect("json");
    assert_eq!(
        parsed,
        serde_json::json!({ "stdout": "hi\n", "stderr": "", "exit_code": 0 })
    );
    assert_eq!(
        port.commands_run(),
        vec!["cd '/home/dev/repo/.worktrees/sess' && echo hi".to_string()]
    );
}

#[tokio::test]
async fn an_unreachable_checkout_fails_the_tool_with_the_ports_reason() {
    // Given — an exec catalog over a remote-shell port that cannot reach its target
    let port = tddy_remote_shell_testing::InMemoryShell::new("buildbox");
    port.has_file(
        "/home/dev/repo/hello.txt",
        "from-the-target",
        tddy_remote_shell::FileMode::TargetDefault,
    )
    .is_unreachable("Could not resolve hostname buildbox");
    let shell = RemoteShell::over(Arc::new(port.clone()), "/home/dev/repo");
    let registry = registry();

    // When
    let outcome = execute_tool_on_shell(
        &tddy_fs_testing::DiskFs,
        &shell,
        "Read",
        r#"{"path":"hello.txt"}"#,
        &registry,
        "ssh-fail-session",
    )
    .await;

    // Then — the tool fails with what the port said: which target, and why it was not reached
    assert!(outcome.is_error, "an unreachable target must be an error");
    assert_eq!(
        outcome.error_message,
        "Read: in-memory target buildbox is unreachable: Could not resolve hostname buildbox"
    );
}

#[tokio::test]
async fn read_over_remote_shell_fails_when_cat_exits_nonzero() {
    // Given — a remote shell where cat exits non-zero with Permission denied
    let port = tddy_remote_shell_testing::InMemoryShell::new("os-user:alice");
    port.answers(
        "cat '/home/alice/repo/secret.txt'",
        tddy_remote_shell::ExecOutput::exited(
            1,
            "cat: /home/alice/repo/secret.txt: Permission denied",
        ),
    );
    let shell = RemoteShell::over(Arc::new(port), "/home/alice/repo");
    let registry = registry();

    // When
    let outcome = execute_tool_on_shell(
        &tddy_fs_testing::DiskFs,
        &shell,
        "Read",
        r#"{"path":"secret.txt"}"#,
        &registry,
        "os-user-read-denied",
    )
    .await;

    // Then — non-zero exit is an error, never an empty file
    assert!(outcome.is_error, "non-zero cat must fail Read");
    assert!(
        outcome.error_message.contains("Permission denied"),
        "error should carry stderr: {}",
        outcome.error_message
    );
}

#[tokio::test]
async fn read_over_remote_shell_applies_offset_and_limit_line_window() {
    // Given — a 4-line file read through a remote shell
    let port = tddy_remote_shell_testing::InMemoryShell::new("os-user:alice");
    port.answers(
        "cat '/home/alice/repo/lines.txt'",
        tddy_remote_shell::ExecOutput::succeeded("one\ntwo\nthree\nfour\n"),
    );
    let shell = RemoteShell::over(Arc::new(port), "/home/alice/repo");
    let registry = registry();

    // When — reading 2 lines starting at offset 1
    let outcome = execute_tool_on_shell(
        &tddy_fs_testing::DiskFs,
        &shell,
        "Read",
        r#"{"path":"lines.txt","offset":1,"limit":2}"#,
        &registry,
        "os-user-read-window",
    )
    .await;

    // Then — only the requested window is returned with truncation metadata
    assert!(
        !outcome.is_error,
        "windowed Read must succeed: {}",
        outcome.error_message
    );
    let parsed: serde_json::Value = serde_json::from_str(&outcome.result_json).expect("json");
    assert_eq!(
        parsed,
        serde_json::json!({
            "content": "two\nthree",
            "truncated": true,
            "total_lines": 4,
        })
    );
}

#[tokio::test]
async fn write_over_remote_shell_fails_when_command_exits_nonzero() {
    // Given — a remote shell where writing exits non-zero
    let port = tddy_remote_shell_testing::InMemoryShell::new("os-user:alice");
    port.answers_when(|_| {
        Some(tddy_remote_shell::ExecOutput::exited(
            1,
            "sh: cannot create /home/alice/repo/out.txt: Permission denied",
        ))
    });
    let shell = RemoteShell::over(Arc::new(port), "/home/alice/repo");
    let registry = registry();

    // When
    let outcome = execute_tool_on_shell(
        &tddy_fs_testing::DiskFs,
        &shell,
        "Write",
        r#"{"path":"out.txt","contents":"hello"}"#,
        &registry,
        "os-user-write-denied",
    )
    .await;

    // Then — Write reports the failure rather than claiming bytes_written
    assert!(outcome.is_error, "non-zero write command must fail Write");
    assert!(
        outcome.error_message.contains("Permission denied"),
        "error should carry stderr: {}",
        outcome.error_message
    );
}

#[tokio::test]
async fn str_replace_over_remote_shell_rejects_non_unique_match() {
    // Given — a file where old_string appears twice
    let port = tddy_remote_shell_testing::InMemoryShell::new("os-user:alice");
    port.answers(
        "cat '/home/alice/repo/dup.txt'",
        tddy_remote_shell::ExecOutput::succeeded("foo\nbar\nfoo\n"),
    );
    let shell = RemoteShell::over(Arc::new(port), "/home/alice/repo");
    let registry = registry();

    // When
    let outcome = execute_tool_on_shell(
        &tddy_fs_testing::DiskFs,
        &shell,
        "StrReplace",
        r#"{"path":"dup.txt","old_string":"foo","new_string":"baz"}"#,
        &registry,
        "os-user-str-replace-dup",
    )
    .await;

    // Then — rejected as non-unique, matching local StrReplace
    assert!(
        outcome.is_error,
        "duplicate old_string must fail StrReplace"
    );
    assert!(
        outcome.error_message.contains("2 times"),
        "error should report match count: {}",
        outcome.error_message
    );
}

#[tokio::test]
async fn delete_over_remote_shell_fails_when_rm_exits_nonzero() {
    // Given — a remote shell where rm fails
    let port = tddy_remote_shell_testing::InMemoryShell::new("os-user:alice");
    port.answers_when(|_| {
        Some(tddy_remote_shell::ExecOutput::exited(
            1,
            "rm: cannot remove '/home/alice/repo/locked.txt': Permission denied",
        ))
    });
    let shell = RemoteShell::over(Arc::new(port), "/home/alice/repo");
    let registry = registry();

    // When
    let outcome = execute_tool_on_shell(
        &tddy_fs_testing::DiskFs,
        &shell,
        "Delete",
        r#"{"path":"locked.txt"}"#,
        &registry,
        "os-user-delete-denied",
    )
    .await;

    // Then — Delete reports the failure rather than claiming deleted: true
    assert!(outcome.is_error, "non-zero rm must fail Delete");
    assert!(
        outcome.error_message.contains("Permission denied"),
        "error should carry stderr: {}",
        outcome.error_message
    );
}

#[tokio::test]
async fn shell_over_remote_shell_reports_negative_exit_status_as_failure() {
    // Given — a remote shell whose command died with status -1 (e.g. killed by signal)
    let port = tddy_remote_shell_testing::InMemoryShell::new("os-user:alice");
    port.answers(
        "cd '/home/alice/repo' && sleep 60",
        tddy_remote_shell::ExecOutput::exited(-1, "killed"),
    );
    let shell = RemoteShell::over(Arc::new(port), "/home/alice/repo");
    let registry = registry();

    // When
    let outcome = execute_tool_on_shell(
        &tddy_fs_testing::DiskFs,
        &shell,
        "Shell",
        r#"{"command":"sleep 60"}"#,
        &registry,
        "os-user-shell-killed",
    )
    .await;

    // Then — exit_code is non-zero (never coerced to 0)
    assert!(!outcome.is_error, "Shell returns exit_code in result_json");
    let parsed: serde_json::Value = serde_json::from_str(&outcome.result_json).expect("json");
    assert_ne!(
        parsed.get("exit_code").and_then(|v| v.as_i64()),
        Some(0),
        "negative status must never become exit_code 0: {}",
        outcome.result_json
    );
}
