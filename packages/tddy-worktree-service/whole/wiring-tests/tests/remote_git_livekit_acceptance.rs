//! Acceptance: a daemon project used as a git remote, end to end — admission, project resolution,
//! the `tddy-remote-git-repo` shim's argv and credentials, stderr and exit propagation — with no
//! `git` at either end.
//!
//! Real `tddy-remote-git-repo` binary, over a real LiveKit server, against the real
//! `remote_git.RemoteGitService`, with the real `auth.LiveKitTokenService` minting the room token
//! over a real Connect-HTTP server. Admitted pack verbs are answered through the service's
//! [`PackSpawner`] port rather than spawning host `git`. The real-git pack-protocol round trips
//! live in `real_git_interop.rs`.
//!
//! PRD: docs/ft/daemon/remote-git-repo.md § End to end (AC5, AC6, AC20–AC23).

#[allow(dead_code)]
mod remote_git_livekit_support;

mod in_memory_projects;

use std::io::Write;
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pretty_assertions::assert_eq;
use remote_git_livekit_support::*;
use serial_test::serial;
use tddy_rpc::Status;
use tddy_worktree_service::remote_git_service::{GitChildRelay, GitServerFrames, PackSpawner};
use tddy_worktree_service_rules::pack_execution::PackExecution;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Debug, Clone)]
struct SpawnedPack {
    execution: PackExecution,
    argv: Vec<String>,
}

/// An in-process [`PackSpawner`] that records every admitted pack verb, reads client stdin to EOF,
/// emits scripted stdout/stderr, and exits with `exit_code`.
struct ScriptedPackSpawner {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    exit_code: i32,
    calls: Mutex<Vec<SpawnedPack>>,
    received_stdin: Arc<Mutex<Vec<u8>>>,
}

impl ScriptedPackSpawner {
    fn succeeding(stdout: &[u8]) -> Arc<Self> {
        Arc::new(Self {
            stdout: stdout.to_vec(),
            stderr: Vec::new(),
            exit_code: 0,
            calls: Mutex::new(Vec::new()),
            received_stdin: Arc::new(Mutex::new(Vec::new())),
        })
    }

    fn failing(stderr: &[u8], exit_code: i32) -> Arc<Self> {
        Arc::new(Self {
            stdout: Vec::new(),
            stderr: stderr.to_vec(),
            exit_code,
            calls: Mutex::new(Vec::new()),
            received_stdin: Arc::new(Mutex::new(Vec::new())),
        })
    }

    fn calls(&self) -> Vec<SpawnedPack> {
        self.calls.lock().unwrap().clone()
    }

    fn received_stdin(&self) -> Vec<u8> {
        self.received_stdin.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl PackSpawner for ScriptedPackSpawner {
    async fn spawn_pack_verb(
        &self,
        execution: &PackExecution,
        argv: Vec<String>,
        _env: Vec<(String, String)>,
    ) -> Result<(GitChildRelay, GitServerFrames), Status> {
        self.calls.lock().unwrap().push(SpawnedPack {
            execution: execution.clone(),
            argv,
        });
        let (stdin_writer, mut stdin_reader) = tokio::io::duplex(64 * 1024);
        let (mut stdout_writer, stdout_reader) = tokio::io::duplex(64 * 1024);
        let (mut stderr_writer, stderr_reader) = tokio::io::duplex(64 * 1024);
        let (exit_tx, exit_rx) = tokio::sync::oneshot::channel();
        let stdout_bytes = self.stdout.clone();
        let stderr_bytes = self.stderr.clone();
        let exit_code = self.exit_code;
        let received = Arc::clone(&self.received_stdin);

        tokio::spawn(async move {
            let mut buf = Vec::new();
            let _ = stdin_reader.read_to_end(&mut buf).await;
            received.lock().unwrap().extend_from_slice(&buf);
            if !stdout_bytes.is_empty() {
                let _ = stdout_writer.write_all(&stdout_bytes).await;
            }
            let _ = stdout_writer.shutdown().await;
            drop(stdout_writer);
            if !stderr_bytes.is_empty() {
                let _ = stderr_writer.write_all(&stderr_bytes).await;
            }
            let _ = stderr_writer.shutdown().await;
            drop(stderr_writer);
            let _ = exit_tx.send(Ok(exit_code));
        });

        Ok(GitChildRelay::from_streamed(
            tddy_remote_shell_api::api::StreamedExec {
                stdin: Box::new(stdin_writer),
                stdout: Box::new(stdout_reader),
                stderr: Box::new(stderr_reader),
                exit: tddy_remote_shell_api::api::StreamedExit::new(async move {
                    exit_rx.await.unwrap_or(Ok(1))
                }),
            },
        ))
    }
}

/// Run the real `tddy-remote-git-repo` binary with `args`, piping `stdin_bytes` and closing stdin.
async fn run_shim(args: Vec<String>, stdin_bytes: Vec<u8>) -> Output {
    tokio::task::spawn_blocking(move || {
        let mut child = Command::new(remote_git_repo_binary())
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("tddy-remote-git-repo must spawn");
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(&stdin_bytes);
        }
        child
            .wait_with_output()
            .expect("tddy-remote-git-repo must exit")
    })
    .await
    .expect("shim task must finish")
}

fn access_args(project: &AServedProject, tail: &[&str]) -> Vec<String> {
    let mut args = vec![
        "--daemon-url".to_string(),
        project.daemon_url.clone(),
        "--session-token".to_string(),
        an_access_token_for(&project.tokens, GITHUB_USER),
    ];
    args.extend(tail.iter().map(|s| s.to_string()));
    args
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn clones_a_daemon_project_onto_the_head_the_origin_is_on() {
    // Given a daemon serving "my-app" behind its PackSpawner port
    let spawner = ScriptedPackSpawner::succeeding(b"0032pack-advertisement\n");
    let project = a_served_project_with_pack_spawner("clone", Arc::clone(&spawner) as _).await;

    // When the real shim opens git-upload-pack for "my-app"
    let output = run_shim(
        access_args(
            &project,
            &[
                &project.daemon_instance_id,
                &format!("git-upload-pack '{PROJECT_NAME}'"),
            ],
        ),
        b"0000".to_vec(),
    )
    .await;

    // Then stdout and stdin round-trip cleanly against the resolved local repo path
    assert!(
        output.status.success(),
        "shim failed ({}): {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"0032pack-advertisement\n");
    assert_eq!(spawner.received_stdin(), b"0000");
    let calls = spawner.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0].execution,
        PackExecution::Local {
            repo_path: project.repo_path.clone()
        }
    );
    assert!(
        calls[0].argv.iter().any(|a| a == "upload-pack"),
        "{calls:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn clones_when_git_passes_ssh_options_ahead_of_the_host() {
    // Given git's `ssh` variant, which prefixes the argv with its protocol-v2 probe
    // (`-o SendEnv=GIT_PROTOCOL`) rather than passing a bare `<host> <command>`
    let spawner = ScriptedPackSpawner::succeeding(b"001eprotocol-v2-ok\n");
    let project =
        a_served_project_with_pack_spawner("clone-ssh-variant", Arc::clone(&spawner) as _).await;

    // When
    let output = run_shim(
        access_args(
            &project,
            &[
                "-o",
                "SendEnv=GIT_PROTOCOL",
                &project.daemon_instance_id,
                &format!("git-upload-pack '{PROJECT_NAME}'"),
            ],
        ),
        b"0000".to_vec(),
    )
    .await;

    // Then the options are dropped rather than mistaken for the host, and the stream succeeds
    assert!(
        output.status.success(),
        "shim failed ({}): {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"001eprotocol-v2-ok\n");
    assert_eq!(spawner.calls().len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn resolves_a_project_by_id_in_the_remote_url_as_well_as_by_name() {
    // Given a remote written with the project's uuid
    let spawner = ScriptedPackSpawner::succeeding(b"resolved-by-id\n");
    let project = a_served_project_with_pack_spawner("by-id", Arc::clone(&spawner) as _).await;

    // When
    let output = run_shim(
        access_args(
            &project,
            &[
                &project.daemon_instance_id,
                &format!("git-upload-pack '{PROJECT_ID}'"),
            ],
        ),
        b"0000".to_vec(),
    )
    .await;

    // Then the service resolved the UUID to the project's local checkout path
    assert!(
        output.status.success(),
        "shim failed ({}): {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"resolved-by-id\n");
    let calls = spawner.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0].execution,
        PackExecution::Local {
            repo_path: project.repo_path.clone()
        }
    );
}

// --- AC5: credentials -------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn clones_with_a_refresh_token_alone_because_an_access_token_expires_in_five_minutes() {
    // Given a client configured with only the 7-day refresh token — the credential a developer
    // puts in a GIT_SSH_COMMAND once and forgets
    let spawner = ScriptedPackSpawner::succeeding(b"refresh-ok\n");
    let project =
        a_served_project_with_pack_spawner("refresh-token", Arc::clone(&spawner) as _).await;
    let refresh = a_refresh_token_for(&project.tokens, GITHUB_USER);

    // When
    let output = run_shim(
        vec![
            "--daemon-url".to_string(),
            project.daemon_url.clone(),
            "--refresh-token".to_string(),
            refresh,
            project.daemon_instance_id.clone(),
            format!("git-upload-pack '{PROJECT_NAME}'"),
        ],
        b"0000".to_vec(),
    )
    .await;

    // Then the exchange, the mint and the stream all happened on the one configured credential
    assert!(
        output.status.success(),
        "shim failed ({}): {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"refresh-ok\n");
    assert_eq!(spawner.calls().len(), 1);
}

// --- AC22 / AC23: push ------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn refuses_a_push_to_the_branch_the_daemon_side_repository_has_checked_out() {
    // Given a daemon whose receive-pack refuses a push to the checked-out branch with stderr and
    // a non-zero exit code
    let refusal = b"remote: error: refusing to update checked out branch: refs/heads/main\n\
                    ! [remote rejected] main -> main (branch is currently checked out)\n";
    let spawner = ScriptedPackSpawner::failing(refusal, 1);
    let project =
        a_served_project_with_pack_spawner("deny-current-branch", Arc::clone(&spawner) as _).await;

    // When the real shim opens git-receive-pack for "my-app"
    let output = run_shim(
        access_args(
            &project,
            &[
                &project.daemon_instance_id,
                &format!("git-receive-pack '{PROJECT_NAME}'"),
            ],
        ),
        b"0000".to_vec(),
    )
    .await;

    // Then the non-zero exit and verbatim stderr reach the client
    assert_eq!(
        output.status.code(),
        Some(1),
        "a refused receive-pack must propagate its non-zero exit code"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("checked out"),
        "the daemon must surface receive-pack's refusal verbatim, got:\n{stderr}"
    );
    let calls = spawner.calls();
    assert_eq!(calls.len(), 1);
    assert!(
        calls[0].argv.iter().any(|a| a == "receive-pack"),
        "{calls:?}"
    );
}

// --- AC6: exit status -------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn surfaces_a_remote_failure_as_a_failing_git_command_rather_than_a_silent_success() {
    // Given a remote naming a project the daemon does not serve
    let spawner = ScriptedPackSpawner::succeeding(b"never-reached\n");
    let project =
        a_served_project_with_pack_spawner("unknown-project", Arc::clone(&spawner) as _).await;

    // When
    let output = run_shim(
        access_args(
            &project,
            &[
                &project.daemon_instance_id,
                "git-upload-pack 'no-such-project'",
            ],
        ),
        Vec::new(),
    )
    .await;

    // Then the shim fails naming the unknown project and nothing is spawned
    assert!(
        !output.status.success(),
        "opening an unknown project must fail"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("no-such-project"),
        "the failure must name the project that could not be resolved, got:\n{stderr}"
    );
    assert!(
        spawner.calls().is_empty(),
        "refused open must spawn nothing"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn refuses_an_unauthenticated_clone_before_any_room_token_is_minted() {
    // Given a client presenting a token this deployment did not sign
    let spawner = ScriptedPackSpawner::succeeding(b"never-reached\n");
    let project =
        a_served_project_with_pack_spawner("unauthenticated", Arc::clone(&spawner) as _).await;

    // When
    let output = run_shim(
        vec![
            "--daemon-url".to_string(),
            project.daemon_url.clone(),
            "--session-token".to_string(),
            "not-a-valid-token".to_string(),
            project.daemon_instance_id.clone(),
            format!("git-upload-pack '{PROJECT_NAME}'"),
        ],
        Vec::new(),
    )
    .await;

    // Then it fails *naming the authentication refusal*. A bare non-zero exit would pass here
    // whether the token was rejected or the whole feature was broken.
    assert!(
        !output.status.success(),
        "an unauthenticated open must fail"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("unauthenticated") && stderr.contains("MintLiveKitToken"),
        "the failure must say the daemon refused to authenticate the token, got:\n{stderr}"
    );
    assert!(spawner.calls().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn reports_an_unreachable_daemon_within_the_connect_timeout() {
    // Given a remote naming a daemon that is not in the room
    let spawner = ScriptedPackSpawner::succeeding(b"never-reached\n");
    let project =
        a_served_project_with_pack_spawner("absent-daemon", Arc::clone(&spawner) as _).await;

    // When
    let started = std::time::Instant::now();
    let output = run_shim(
        access_args(
            &project,
            &[
                "--connect-timeout-secs",
                "2",
                "absent-daemon",
                &format!("git-upload-pack '{PROJECT_NAME}'"),
            ],
        ),
        Vec::new(),
    )
    .await;

    // Then it fails promptly, naming the participant it waited for
    assert!(!output.status.success(), "an absent daemon must fail");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("daemon-absent-daemon") && stderr.contains("not in the room"),
        "the failure must name the daemon it waited for, got:\n{stderr}"
    );
    // 10s ceiling for a 2s wait: the mint round trip and LiveKit room connect sit either side of
    // it, and none of them is the thing under test.
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "the connect timeout must bound the wait, took {:?}",
        started.elapsed()
    );
}
