//! The session-spawn port of an unsupervised daemon: the request reaches the forked spawn worker,
//! the started process comes back, and a worker that never answers is a timeout naming nobody.
//!
//! The worker loop runs on a thread of the test process over real pipes, and the tool is a
//! stand-in `tddy-coder`. Everything runs as the current OS user.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tddy_daemon_kernel_config::livekit_creds::LiveKitCreds;
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_spawn::api::session_spawn::{
    SessionSpawnError, SessionSpawnRequest, SessionSpawner, SpawnOptions,
};
use tddy_spawn::session_spawner::BackendSessionSpawner;
use tddy_spawn::spawn_worker::{client_over, spawn_worker_over, PipeEnd, SpawnClient};
use tddy_spawn::supervisor_client::SpawnBackendChoice;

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

fn a_pipe() -> (PipeEnd, PipeEnd) {
    PipeEnd::pair().expect("a pipe")
}

fn a_livekit() -> LiveKitCreds {
    LiveKitCreds {
        url: "ws://127.0.0.1:7880".to_string(),
        api_key: "test-key".to_string(),
        api_secret: "test-secret".to_string(),
        common_room: None,
        daemon_instance_id: None,
    }
}

/// A stand-in `tddy-coder` that runs until the test is over, and the places it runs in.
struct ATool {
    path: PathBuf,
    release: PathBuf,
    data_dir: tempfile::TempDir,
    repo: tempfile::TempDir,
    _dir: tempfile::TempDir,
}

impl Drop for ATool {
    fn drop(&mut self) {
        let _ = std::fs::write(&self.release, "");
    }
}

fn a_long_running_tool() -> ATool {
    let dir = tempfile::tempdir().unwrap();
    let release = dir.path().join("release");
    let path = dir.path().join("fake-tddy-coder.sh");
    std::fs::write(
        &path,
        format!(
            "#!/bin/sh\nuntil [ -e \"{}\" ]; do sleep 0.05; done\n",
            release.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    ATool {
        path,
        release,
        data_dir: tempfile::tempdir().unwrap(),
        repo: tempfile::tempdir().unwrap(),
        _dir: dir,
    }
}

fn a_daemon_whose_spawn_deadline_is(secs: u64) -> DaemonConfig {
    DaemonConfig {
        spawn_worker_request_timeout_secs: secs,
        spawn_startup_grace_period_ms: 300,
        spawn_startup_poll_interval_ms: 10,
        ..Default::default()
    }
}

fn a_spawner_over(
    worker: SpawnClient,
    config: DaemonConfig,
    data_dir: &Path,
) -> impl SessionSpawner {
    BackendSessionSpawner::new(
        SpawnBackendChoice::ForkedWorker,
        Some(Arc::new(worker)),
        Arc::new(config),
        data_dir.to_path_buf(),
        tddy_fs_testing::disk_fs(),
    )
}

#[tokio::test]
async fn a_tool_started_through_the_worker_is_reported_back() {
    // Given
    let tool = a_long_running_tool();
    let (request_reader, request_writer) = a_pipe();
    let (response_reader, response_writer) = a_pipe();
    let _worker = spawn_worker_over(
        tddy_workspace_bins::git_stub::git_program(),
        tddy_fs_testing::disk_fs(),
        request_reader,
        response_writer,
    );
    let spawner = a_spawner_over(
        client_over(request_writer, response_reader, 4242),
        a_daemon_whose_spawn_deadline_is(60),
        tool.data_dir.path(),
    );

    // When
    let spawned = spawner
        .spawn_session(SessionSpawnRequest {
            os_user: &current_os_user(),
            tool_path: tool.path.to_str().unwrap(),
            repo_path: tool.repo.path(),
            livekit: &a_livekit(),
            options: SpawnOptions {
                new_session_id: Some("ported-session"),
                ..Default::default()
            },
        })
        .await
        .expect("the worker spawns the tool");

    // Then
    assert_eq!(spawned.session_id, "ported-session");
    assert_eq!(spawned.livekit_room, "daemon-ported-session");
}

#[tokio::test]
async fn a_worker_that_never_answers_is_a_timeout_that_names_nobody() {
    // Given a worker whose pipes are open and which nothing serves
    let tool = a_long_running_tool();
    let (_request_reader, request_writer) = a_pipe();
    let (response_reader, response_writer) = a_pipe();
    let spawner = a_spawner_over(
        client_over(request_writer, response_reader, 4242),
        a_daemon_whose_spawn_deadline_is(1),
        tool.data_dir.path(),
    );

    // When
    let outcome = spawner
        .spawn_session(SessionSpawnRequest {
            os_user: &current_os_user(),
            tool_path: tool.path.to_str().unwrap(),
            repo_path: tool.repo.path(),
            livekit: &a_livekit(),
            options: SpawnOptions::default(),
        })
        .await;

    // Closing the response pipe ends the pending request, so the blocking thread waiting on it
    // is free before the runtime shuts down.
    drop(response_writer);

    // Then
    assert!(
        matches!(
            outcome,
            Err(SessionSpawnError::TimedOut { via: None, after }) if after == Duration::from_secs(1)
        ),
        "expected a timeout naming nobody, got {outcome:?}"
    );
}
