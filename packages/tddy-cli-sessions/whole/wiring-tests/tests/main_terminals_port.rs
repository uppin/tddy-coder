//! A main terminal spawned, watched and recorded through the ports of the manager's interface
//! (`MainTerminals`, `SessionTerminal`), as another module reaches the manager.
//!
//! The PTY is real: stub shell agents that print what they were started with.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tddy_cli_sessions::api::{MainTerminals, RenderedMain, SessionTerminal};
use tddy_cli_sessions::cli_session_manager::{main_capture_recording_path, CliSessionManager};
use tddy_task_handle::TaskStatus;
use tddy_testing_commons::wait::eventually_awaiting;

const SESSION: &str = "019fb0c1-main-terminals-port";

/// A safety net for the stub to speak or exit, not a prediction of how long it takes.
const OBSERVE: Duration = Duration::from_secs(10);

fn a_manager() -> Arc<dyn MainTerminals> {
    Arc::new(
        CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_pty_spawner(Arc::new(tddy_pty::NativePtySpawner)),
    )
}

/// An executable running `script` with `/bin/sh`.
fn an_agent_running(dir: &Path, script: &str) -> PathBuf {
    let path = dir.join("stub_agent.sh");
    std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn a_main_running(dir: &Path, program: &Path) -> RenderedMain {
    RenderedMain {
        session_type: "agent-cli".to_string(),
        worktree_path: dir.to_path_buf(),
        model: String::new(),
        argv: vec![program.to_string_lossy().into_owned()],
        prompt: None,
        flags: Vec::new(),
        env: Vec::new(),
        os_user: None,
        on_exit: None,
    }
}

fn printed_by(terminal: &dyn SessionTerminal) -> String {
    let capture = terminal.capture();
    let capture = capture.lock().unwrap();
    String::from_utf8_lossy(capture.buffered_bytes()).into_owned()
}

async fn the_end_of(terminal: &dyn SessionTerminal) {
    let mut ended = terminal.ended();
    tokio::time::timeout(OBSERVE, async {
        while !*ended.borrow() {
            if ended.changed().await.is_err() {
                break;
            }
        }
    })
    .await
    .expect("the agent's terminal never ended");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_main_spawned_through_the_port_runs_with_only_the_environment_it_is_given() {
    // Given: an agent that prints its environment
    let dir = tempfile::tempdir().unwrap();
    let agent = an_agent_running(dir.path(), "/usr/bin/env");
    let mut main = a_main_running(dir.path(), &agent);
    main.env = vec![("GIVEN_TO_THE_AGENT".to_string(), "yes".to_string())];

    // When
    let terminal = a_manager()
        .spawn_main(SESSION, main)
        .await
        .expect("agent spawned");
    the_end_of(terminal.as_ref()).await;

    // Then: it saw what it was given, and nothing of the daemon's own `HOME`
    let printed = printed_by(terminal.as_ref());
    assert!(printed.contains("GIVEN_TO_THE_AGENT=yes"), "{printed:?}");
    assert!(
        !printed.lines().any(|line| line.starts_with("HOME=")),
        "{printed:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_main_spawned_through_the_port_gets_its_flags_before_its_prompt() {
    // Given: an agent that prints each argument, with a prompt and a flag
    let dir = tempfile::tempdir().unwrap();
    let agent = an_agent_running(dir.path(), r#"printf '[%s]' "$@""#);
    let mut main = a_main_running(dir.path(), &agent);
    main.argv.push("fix the build".to_string());
    main.prompt = Some("fix the build".to_string());
    main.flags = vec!["--mcp-config".to_string(), "mcp.json".to_string()];

    // When
    let terminal = a_manager()
        .spawn_main(SESSION, main)
        .await
        .expect("agent spawned");
    the_end_of(terminal.as_ref()).await;

    // Then
    let printed = printed_by(terminal.as_ref());
    assert!(
        printed.contains("[--mcp-config][mcp.json][fix the build]"),
        "{printed:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_main_recorded_through_the_port_is_written_where_its_history_is_read_from() {
    // Given: a running agent that has printed a line
    let dir = tempfile::tempdir().unwrap();
    let data_dir = tempfile::tempdir().unwrap();
    let agent = an_agent_running(dir.path(), "printf 'kept-in-history'\nexec sleep 30");
    let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
        .with_pty_spawner(Arc::new(tddy_pty::NativePtySpawner));
    let terminals: &dyn MainTerminals = &manager;
    let terminal = terminals
        .spawn_main(SESSION, a_main_running(dir.path(), &agent))
        .await
        .expect("agent spawned");
    eventually_awaiting("the agent to print", OBSERVE, || async {
        let printed = printed_by(terminal.as_ref());
        if printed.contains("kept-in-history") {
            Ok(())
        } else {
            Err(printed)
        }
    })
    .await;

    // When
    terminals.record_main(SESSION, data_dir.path()).await;

    // Then
    let recording = main_capture_recording_path(data_dir.path(), SESSION);
    eventually_awaiting("the recording to hold the line", OBSERVE, || async {
        let recorded = std::fs::read(&recording).unwrap_or_default();
        let recorded = String::from_utf8_lossy(&recorded).into_owned();
        if recorded.contains("kept-in-history") {
            Ok(())
        } else {
            Err(recorded)
        }
    })
    .await;
    manager.stop_session(SESSION).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_main_that_exited_reports_its_end_its_status_and_its_last_output() {
    // Given: an agent that prints its last words and exits with code 3
    let dir = tempfile::tempdir().unwrap();
    let agent = an_agent_running(dir.path(), "printf 'boom'\nexit 3");

    // When
    let terminal = a_manager()
        .spawn_main(SESSION, a_main_running(dir.path(), &agent))
        .await
        .expect("agent spawned");
    the_end_of(terminal.as_ref()).await;

    // Then
    assert!(terminal.pid() > 0);
    assert_eq!(
        terminal.task_status(),
        TaskStatus::Completed { exit_code: Some(3) }
    );
    let printed = printed_by(terminal.as_ref());
    assert!(printed.contains("boom"), "{printed:?}");
}
