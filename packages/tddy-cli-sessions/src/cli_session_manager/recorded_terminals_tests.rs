//! [`CliSessionManager::start_terminal_under_id`]: a tab comes back under the id it was recorded with.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_spawn_api::api::user_terminals::{UserTerminal, UserTerminalRequest, UserTerminals};
use tddy_task_api::api::TaskStatus;

use super::{CliSessionManager, RecordedTerminal, MAIN_TERMINAL_ID};

const RECORDED_ID: &str = "01a1f5aa-0000-7000-8000-000000000001";

fn an_agent_holding_its_pty() -> RecordedTerminal {
    RecordedTerminal::Agent {
        kind: "muse-cli".to_string(),
        argv: vec!["/bin/cat".to_string()],
    }
}

#[tokio::test]
async fn a_terminal_started_under_a_recorded_id_is_listed_under_that_id() {
    // Given
    let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
        .with_pty_spawner(tddy_pty_testing::a_pty_spawner());
    let worktree = tempfile::tempdir().unwrap();

    // When
    manager
        .start_terminal_under_id(
            "recorded-session",
            RECORDED_ID,
            worktree.path().to_path_buf(),
            an_agent_holding_its_pty(),
            None,
        )
        .await
        .expect("the tab starts under its recorded id");

    // Then
    let listed: Vec<String> = manager
        .list_terminals("recorded-session")
        .await
        .iter()
        .map(|t| t.terminal_id.clone())
        .collect();
    assert_eq!(listed, vec![RECORDED_ID.to_string()]);
    manager.kill_all().await;
}

#[tokio::test]
async fn a_shell_started_under_a_recorded_id_is_a_bash_terminal() {
    // Given
    let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
        .with_pty_spawner(tddy_pty_testing::a_pty_spawner());
    let worktree = tempfile::tempdir().unwrap();

    // When
    let shell = manager
        .start_terminal_under_id(
            "recorded-shell",
            RECORDED_ID,
            worktree.path().to_path_buf(),
            RecordedTerminal::Shell {
                shell_path: "/bin/sh".to_string(),
            },
            None,
        )
        .await
        .expect("the shell starts under its recorded id");

    // Then
    assert_eq!(shell.kind, "bash");
    manager.kill_all().await;
}

#[tokio::test]
async fn the_main_id_is_refused() {
    // Given
    let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
        .with_pty_spawner(tddy_pty_testing::a_pty_spawner());
    let worktree = tempfile::tempdir().unwrap();

    // When
    let started = manager
        .start_terminal_under_id(
            "recorded-main",
            MAIN_TERMINAL_ID,
            worktree.path().to_path_buf(),
            an_agent_holding_its_pty(),
            None,
        )
        .await;

    // Then
    assert!(started.is_err(), "main is restored by its own resume path");
}

#[tokio::test]
async fn an_id_already_live_in_the_session_is_refused() {
    // Given a tab already running under the recorded id
    let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
        .with_pty_spawner(tddy_pty_testing::a_pty_spawner());
    let worktree = tempfile::tempdir().unwrap();
    manager
        .start_terminal_under_id(
            "recorded-twice",
            RECORDED_ID,
            worktree.path().to_path_buf(),
            an_agent_holding_its_pty(),
            None,
        )
        .await
        .expect("the first start succeeds");

    // When
    let again = manager
        .start_terminal_under_id(
            "recorded-twice",
            RECORDED_ID,
            worktree.path().to_path_buf(),
            an_agent_holding_its_pty(),
            None,
        )
        .await;

    // Then
    assert!(again.is_err(), "one live terminal per id");
    manager.kill_all().await;
}

/// The session's user on a supervised host: an account other than this process's.
const ANOTHER_USER: &str = "mantas-on-a-supervised-host";

/// The terminals of a supervised host whose supervisor is not answering: every open is refused.
#[derive(Debug)]
struct UnansweredSupervisor {
    socket: PathBuf,
}

#[async_trait]
impl UserTerminals for UnansweredSupervisor {
    fn supervisor_socket(&self) -> Option<PathBuf> {
        Some(self.socket.clone())
    }

    async fn open(&self, _request: UserTerminalRequest) -> anyhow::Result<UserTerminal> {
        Err(anyhow::anyhow!("the supervisor is not answering"))
    }

    async fn wait_for_exit(&self, pid: u32) -> TaskStatus {
        unreachable!("no terminal was opened, so PTY {pid} is not waited for")
    }

    async fn stop(&self, pid: u32) {
        unreachable!("no terminal was opened, so PTY {pid} is not stopped")
    }
}

/// A manager on a supervised host whose supervisor is not answering: a tab the supervisor is asked
/// for fails, so a tab that started anyway was started by this process, as its own user.
fn a_manager_on_a_supervised_host(supervisor_dir: &std::path::Path) -> CliSessionManager {
    let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
        .with_pty_spawner(tddy_pty_testing::a_pty_spawner());
    manager.set_user_terminals(Arc::new(UnansweredSupervisor {
        socket: supervisor_dir.join("supervisor.sock"),
    }));
    manager
}

#[tokio::test]
async fn a_supervised_users_shell_tab_is_asked_of_the_supervisor() {
    // Given a supervised host, and a session of another user
    let supervisor_dir = tempfile::tempdir().unwrap();
    let manager = a_manager_on_a_supervised_host(supervisor_dir.path());
    let worktree = tempfile::tempdir().unwrap();

    // When a shell tab is opened for that user
    let started = manager
        .start_terminal(
            "supervised-shell",
            worktree.path().to_path_buf(),
            "/bin/sh",
            Some(ANOTHER_USER),
        )
        .await;

    // Then it was the supervisor's to start, and no shell runs as this process
    let started_here = manager.list_terminals("supervised-shell").await.len();
    manager.kill_all().await;
    assert_eq!((started.is_err(), started_here), (true, 0));
}

#[tokio::test]
async fn a_supervised_users_restored_agent_tab_is_asked_of_the_supervisor() {
    // Given a supervised host, and a session of another user with an agent tab recorded
    let supervisor_dir = tempfile::tempdir().unwrap();
    let manager = a_manager_on_a_supervised_host(supervisor_dir.path());
    let worktree = tempfile::tempdir().unwrap();

    // When the tab is brought back under its recorded id
    let started = manager
        .start_terminal_under_id(
            "supervised-agent",
            RECORDED_ID,
            worktree.path().to_path_buf(),
            an_agent_holding_its_pty(),
            Some(ANOTHER_USER),
        )
        .await;

    // Then it was the supervisor's to start, and no agent runs as this process
    let started_here = manager.list_terminals("supervised-agent").await.len();
    manager.kill_all().await;
    assert_eq!((started.is_err(), started_here), (true, 0));
}

#[tokio::test]
async fn a_manager_with_no_spawner_refuses_a_terminal_by_name_and_lists_none() {
    // Given a manager nothing installed a PTY spawner in
    let manager = CliSessionManager::new(tddy_fs_testing::disk_fs());
    let worktree = tempfile::tempdir().unwrap();

    // When a terminal is asked for
    let refusal = manager
        .start_terminal("no-spawner", worktree.path().to_path_buf(), "/bin/sh", None)
        .await
        .err()
        .map(|error| error.to_string());

    // Then the refusal names what is missing, and no terminal is listed
    let listed = manager.list_terminals("no-spawner").await.len();
    assert_eq!(
        (refusal.as_deref(), listed),
        (
            Some("no PTY spawner is installed in this session manager"),
            0
        )
    );
}
