//! The session-spawn port of a supervised daemon: a supervisor that cannot be reached or does not
//! answer is an error, and the session is never started by the daemon instead.
//!
//! Alone in its binary because it fills the process's supervisor slot with a stub.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tddy_daemon_kernel_config::livekit_creds::LiveKitCreds;
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_spawn::api::session_spawn::{
    SessionSpawnError, SessionSpawnRequest, SessionSpawner, SpawnOptions, SpawnResult,
};
use tddy_spawn::session_spawner::BackendSessionSpawner;
use tddy_spawn::supervisor_client::SpawnBackendChoice;
use tddy_spawn::supervisors_slot::install_supervisors;
use tddy_supervisor_api::api::calls::{SupervisorCalls, Supervisors};
use tddy_supervisor_api::api::error::SupervisorError;

const REFUSES: &str = "/run/refuses.sock";
const NEVER_ANSWERS: &str = "/run/never-answers.sock";

/// Refuses on [`REFUSES`], and never answers on any other socket.
struct AStubSupervisor;

#[async_trait]
impl Supervisors for AStubSupervisor {
    async fn connect(
        &self,
        socket_path: &Path,
    ) -> Result<Box<dyn SupervisorCalls>, SupervisorError> {
        if socket_path == Path::new(REFUSES) {
            return Err(SupervisorError::Denied);
        }
        std::future::pending().await
    }
}

fn current_os_user() -> String {
    let output = std::process::Command::new("id")
        .arg("-un")
        .output()
        .expect("`id -un` runs");
    String::from_utf8(output.stdout)
        .expect("a user name is UTF-8")
        .trim()
        .to_string()
}

/// A stand-in `tddy-coder` that leaves a mark if anything runs it, and the places it would run in.
struct ATool {
    path: PathBuf,
    ran: PathBuf,
    data_dir: tempfile::TempDir,
    repo: tempfile::TempDir,
    _dir: tempfile::TempDir,
}

fn a_tool_that_marks_that_it_ran() -> ATool {
    let dir = tempfile::tempdir().unwrap();
    let ran = dir.path().join("ran");
    let path = dir.path().join("fake-tddy-coder.sh");
    std::fs::write(&path, format!("#!/bin/sh\ntouch \"{}\"\n", ran.display())).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    ATool {
        path,
        ran,
        data_dir: tempfile::tempdir().unwrap(),
        repo: tempfile::tempdir().unwrap(),
        _dir: dir,
    }
}

async fn spawning_through_the_supervisor_at(
    socket: &str,
    tool: &ATool,
) -> Result<SpawnResult, SessionSpawnError> {
    let _ = install_supervisors(Arc::new(AStubSupervisor));
    let spawner = BackendSessionSpawner::new(
        SpawnBackendChoice::Supervisor {
            socket_path: PathBuf::from(socket),
        },
        None,
        Arc::new(DaemonConfig {
            spawn_worker_request_timeout_secs: 1,
            ..Default::default()
        }),
        tool.data_dir.path().to_path_buf(),
        tddy_fs_testing::disk_fs(),
    );
    let livekit = LiveKitCreds {
        url: "ws://127.0.0.1:7880".to_string(),
        api_key: "test-key".to_string(),
        api_secret: "test-secret".to_string(),
        common_room: None,
        daemon_instance_id: None,
    };
    spawner
        .spawn_session(SessionSpawnRequest {
            os_user: &current_os_user(),
            tool_path: tool.path.to_str().unwrap(),
            repo_path: tool.repo.path(),
            livekit: &livekit,
            options: SpawnOptions::default(),
        })
        .await
}

#[tokio::test]
async fn a_refusal_is_reported_and_nothing_is_spawned_here_instead() {
    // Given
    let tool = a_tool_that_marks_that_it_ran();

    // When
    let outcome = spawning_through_the_supervisor_at(REFUSES, &tool).await;

    // Then
    let error = outcome.expect_err("the supervisor refused");
    assert!(
        format!("{error:#}").contains("request denied"),
        "the refusal is reported: {error:#}"
    );
    assert!(!tool.ran.exists(), "the daemon started the tool itself");
}

#[tokio::test]
async fn a_supervisor_that_never_answers_is_a_timeout_that_names_it() {
    // Given
    let tool = a_tool_that_marks_that_it_ran();

    // When
    let outcome = spawning_through_the_supervisor_at(NEVER_ANSWERS, &tool).await;

    // Then
    assert!(
        matches!(
            outcome,
            Err(SessionSpawnError::TimedOut { via: Some("tddy-supervisor"), after })
                if after == Duration::from_secs(1)
        ),
        "expected a timeout naming the supervisor, got {outcome:?}"
    );
}
