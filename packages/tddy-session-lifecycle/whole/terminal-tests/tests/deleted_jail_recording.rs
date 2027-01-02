//! What stops a jailed session for its delete (Telegram's delete goes through [`HeldSessions`]) also
//! ends the recording of its terminal: the recorder writes into the session's directory and creates
//! it when it is missing, so one left running brings a deleted session's directory back.
//!
//! Feature: docs/ft/daemon/terminal-sessions.md § History of a stopped agent terminal

#[path = "../../../tests/sandbox_tab_support/mod.rs"]
mod sandbox_tab_support;
#[path = "../../../tests/support/mod.rs"]
mod support;

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tddy_daemon_kernel::live_sessions::HeldSessions;
use tddy_daemon_sandbox::sandbox_session::{
    SandboxSessionManager, SandboxSessionState, SandboxSessionStateInit,
};
use tddy_session_lifecycle::cli_session_manager::CliSessionManager;
use tddy_session_lifecycle::terminal_session_adapter::DaemonTerminalSessionStore;
use tddy_task_terminal::TerminalCapture;
use tddy_testing_commons::wait::eventually;
use tokio::sync::{broadcast, mpsc};

use sandbox_tab_support::a_stand_in_runner;
use support::OBSERVE;

const SESSION: &str = "deleted-jailed-session";
const INTERVAL: Duration = Duration::from_millis(50);

/// Jails holding [`SESSION`], each terminal recorded every [`INTERVAL`].
async fn sandboxes_holding_the_session(dir: &Path) -> Arc<SandboxSessionManager> {
    let sandboxes = Arc::new(SandboxSessionManager::new().with_recording_interval(INTERVAL));
    let (stdout_tx, _) = broadcast::channel(8);
    let (stdin_tx, _) = mpsc::unbounded_channel();
    let jail = SandboxSessionState::new(SandboxSessionStateInit {
        pid: 4242,
        worktree_path: dir.to_path_buf(),
        stdout_tx,
        capture: Arc::new(Mutex::new(TerminalCapture::new())),
        stdin_tx,
        ready_marker: dir.join("unused.ready"),
        handle: a_stand_in_runner(dir),
        managed_workflow: None,
    });
    sandboxes.insert(SESSION.to_string(), Arc::new(jail)).await;
    sandboxes
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_jailed_session_stopped_for_its_delete_does_not_write_its_directory_back() {
    let _ = tddy_core::toolcall::install_stdio_framing(tddy_stdio_testing::framing());
    // Given a jailed session whose terminal is recorded in its session's directory
    let unused = tempfile::tempdir().unwrap();
    let sessions = tempfile::tempdir().unwrap();
    let session_dir = sessions.path().join(SESSION);
    let recording = session_dir.join("terminals/main.capture");
    let sandboxes = sandboxes_holding_the_session(unused.path()).await;
    let store = DaemonTerminalSessionStore::new(
        tddy_fs_testing::disk_fs(),
        Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
        Arc::clone(&sandboxes),
    );
    sandboxes
        .record_main_capture(tddy_fs_testing::disk_fs(), SESSION, recording.clone())
        .await;
    eventually("the first recording", OBSERVE, || {
        if recording.exists() {
            Ok(())
        } else {
            Err("nothing is recorded yet".to_string())
        }
    })
    .await;

    // When what the daemon holds of it is stopped, its directory is deleted at once, and several
    // recording intervals pass
    HeldSessions::stop_session(&store, SESSION).await;
    std::fs::remove_dir_all(&session_dir).expect("nothing writes into the directory any more");
    tokio::time::sleep(INTERVAL * 4).await;

    // Then it stays deleted
    assert!(
        !session_dir.exists(),
        "the recorder wrote the deleted session's directory back"
    );
}
