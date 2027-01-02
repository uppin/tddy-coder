//! The wheel inside tmux (`#term-buffer` 2/3): a tmux session tddy creates has the mouse on and
//! 10,000 lines of history, so a wheel report written to its client — the bytes the browser sends —
//! reaches a pane program that tracks the mouse, and scrolls tmux's own history (copy-mode) over one
//! that does not. A session tddy did not create is never changed.
//!
//! A private tmux server per test (`TMUX_TMPDIR`), as the current OS user. The tests set the
//! process-wide `TMUX_TMPDIR`, so they hold one lock for their whole run.

#[path = "support/own_user_processes.rs"]
mod own_user_processes;

use std::path::Path;
use std::process::{Command, Output};
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use tddy_cli_sessions::cli_session_manager::pty_handle::PtyHandle;
use tddy_cli_sessions::cli_session_manager::CliSessionManager;
use tddy_cli_sessions::tmux::{
    ensure_tmux_new_tab_session, history_limit_args, mouse_on_args, start_agent_tmux_session,
    AgentTmuxStart, TDDY_TMUX_HISTORY_LIMIT,
};
use tddy_testing_commons::wait::eventually;
use tokio::sync::broadcast;

/// How long tmux may take to act on input: a safety net, not a prediction.
const OBSERVE: Duration = Duration::from_secs(15);

const SESSION_ID: &str = "mouse-session";
const TMUX_SESSION: &str = "tddy-mouse";

/// The SGR mouse report a terminal sends for one wheel notch up at column 10, row 5.
const SGR_WHEEL_UP: &[u8] = b"\x1b[<64;10;5M";

/// `TMUX_TMPDIR` is process-wide.
static TMUX_ENV: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct PrivateTmux {
    socket_dir: tempfile::TempDir,
}

impl PrivateTmux {
    /// A private tmux server with no session yet.
    fn started() -> Self {
        let tmux = Self {
            socket_dir: tempfile::tempdir().unwrap(),
        };
        std::env::set_var("TMUX_TMPDIR", tmux.socket_dir.path());
        std::env::remove_var("TMUX");
        std::env::remove_var("TDDY_TMUX_BINARY");
        own_user_processes::install();
        tmux
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new("tmux")
            .env("TMUX_TMPDIR", self.socket_dir.path())
            .env_remove("TMUX")
            .args(args)
            .output()
            .expect("tmux runs")
    }

    /// `format` expanded against session `name`'s current pane.
    fn pane_format(&self, name: &str, format: &str) -> String {
        let target = format!("={name}:");
        String::from_utf8_lossy(
            &self
                .run(&["display-message", "-p", "-t", &target, format])
                .stdout,
        )
        .trim_end()
        .to_string()
    }

    /// Session `name`'s own value of a session option, as `show-options` prints it (`""` when unset).
    fn session_option(&self, name: &str, option: &str) -> String {
        let target = format!("={name}:");
        String::from_utf8_lossy(&self.run(&["show-options", "-t", &target, option]).stdout)
            .trim_end()
            .to_string()
    }

    /// A session the user made themselves, running a shell.
    fn a_users_own_session(&self, name: &str) {
        assert!(self
            .run(&["new-session", "-d", "-s", name, "--", "/bin/sh"])
            .status
            .success());
    }

    async fn has_a_client_in(&self, name: &str) {
        eventually("the client to attach", OBSERVE, || {
            (!self.run(&["list-clients", "-t", name]).stdout.is_empty())
                .then_some(())
                .ok_or_else(|| "no client attached yet".to_string())
        })
        .await;
    }

    async fn pane_is_in_copy_mode(&self, name: &str) {
        eventually("the pane to enter copy-mode", OBSERVE, || {
            (self.pane_format(name, "#{pane_in_mode}") == "1")
                .then_some(())
                .ok_or_else(|| "the pane is not in a mode".to_string())
        })
        .await;
    }
}

impl Drop for PrivateTmux {
    fn drop(&mut self) {
        let _ = self.run(&["kill-server"]);
        std::env::remove_var("TMUX_TMPDIR");
    }
}

fn this_os_user() -> String {
    std::env::var("USER").expect("USER names the OS user running the test")
}

/// `argv` running in tmux session `name` as an agent session would: what [`start_agent_tmux_session`] starts.
fn an_agent_session_in_tmux(worktree: &Path, session_dir: &Path, name: &str, argv: &[&str]) {
    start_agent_tmux_session(&AgentTmuxStart {
        fs: tddy_fs_testing::disk_fs(),
        os_user: &this_os_user(),
        name,
        worktree,
        session_dir,
        env: &[],
        argv: &argv.iter().map(|arg| arg.to_string()).collect::<Vec<_>>(),
        remain_on_exit: false,
    })
    .expect("the agent session starts");
}

/// A tmux client attached to `name`, as the daemon attaches the browser's terminal to it.
async fn a_client_attached_to(worktree: &Path, name: &str) -> (CliSessionManager, Arc<PtyHandle>) {
    let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
        .with_pty_spawner(tddy_pty_testing::a_pty_spawner());
    let handle = manager
        .attach_main_to_tmux(
            SESSION_ID,
            worktree.to_path_buf(),
            &this_os_user(),
            "agent-cli",
            name,
        )
        .await
        .expect("the client attaches");
    (manager, handle)
}

/// Everything `client` shows the browser from now on.
fn what_the_client_shows(client: &PtyHandle) -> Arc<std::sync::Mutex<Vec<u8>>> {
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut output = client.stdout_tx.subscribe();
    tokio::spawn({
        let seen = Arc::clone(&seen);
        async move {
            loop {
                match output.recv().await {
                    Ok(chunk) => seen.lock().unwrap().extend_from_slice(&chunk),
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    });
    seen
}

/// The browser's bytes, written to the client's terminal.
fn the_browser_sends(client: &PtyHandle, bytes: &[u8]) {
    client
        .stdin_tx
        .send(Bytes::copy_from_slice(bytes))
        .expect("the client's input is open");
}

#[test]
fn mouse_on_args_target_the_session_exactly() {
    assert_eq!(
        mouse_on_args("tddy-abc"),
        ["set-option", "-t", "=tddy-abc:", "mouse", "on"]
    );
}

#[test]
fn history_limit_args_carry_the_limit() {
    assert_eq!(
        history_limit_args("tddy-abc", TDDY_TMUX_HISTORY_LIMIT),
        ["set-option", "-t", "=tddy-abc:", "history-limit", "10000"]
    );
}

#[tokio::test]
async fn an_agent_tmux_session_has_mouse_on() {
    let _env = TMUX_ENV.lock().await;
    // Given
    let tmux = PrivateTmux::started();
    let worktree = tempfile::tempdir().unwrap();
    let session_dir = tempfile::tempdir().unwrap();

    // When tddy starts an agent in tmux
    an_agent_session_in_tmux(
        worktree.path(),
        session_dir.path(),
        TMUX_SESSION,
        &["/bin/sh"],
    );

    // Then
    assert_eq!(tmux.session_option(TMUX_SESSION, "mouse"), "mouse on");
}

#[tokio::test]
async fn an_agent_tmux_sessions_pane_keeps_ten_thousand_lines_of_history() {
    let _env = TMUX_ENV.lock().await;
    // Given
    let tmux = PrivateTmux::started();
    let worktree = tempfile::tempdir().unwrap();
    let session_dir = tempfile::tempdir().unwrap();

    // When
    an_agent_session_in_tmux(
        worktree.path(),
        session_dir.path(),
        TMUX_SESSION,
        &["/bin/sh"],
    );

    // Then — the agent's own pane, not only panes made later
    assert_eq!(tmux.pane_format(TMUX_SESSION, "#{history_limit}"), "10000");
}

#[tokio::test]
async fn a_session_tddy_did_not_create_keeps_its_own_mouse_setting_when_attached() {
    let _env = TMUX_ENV.lock().await;
    // Given the user's own tmux session
    let tmux = PrivateTmux::started();
    let worktree = tempfile::tempdir().unwrap();
    tmux.a_users_own_session("users-own");

    // When a tab attaches a client to it
    let (_manager, _client) = a_client_attached_to(worktree.path(), "users-own").await;
    tmux.has_a_client_in("users-own").await;

    // Then no option of the session was set
    assert_eq!(tmux.session_option("users-own", "mouse"), "");
}

#[tokio::test]
async fn the_client_asks_the_browsers_terminal_for_sgr_mouse_reports() {
    let _env = TMUX_ENV.lock().await;
    // Given an agent session running a shell
    let tmux = PrivateTmux::started();
    let worktree = tempfile::tempdir().unwrap();
    let session_dir = tempfile::tempdir().unwrap();
    an_agent_session_in_tmux(
        worktree.path(),
        session_dir.path(),
        TMUX_SESSION,
        &["/bin/sh"],
    );

    // When the browser's terminal is attached to it
    let (_manager, client) = a_client_attached_to(worktree.path(), TMUX_SESSION).await;
    let shown = what_the_client_shows(&client);
    tmux.has_a_client_in(TMUX_SESSION).await;
    the_browser_sends(&client, b"\x1b]resize;100;30\x07");

    // Then tmux turns SGR mouse reporting on at that terminal — without it the browser turns the
    // wheel into arrow keys, which the agent reads as prompt history
    eventually("SGR mouse reporting to be requested", OBSERVE, || {
        let shown = shown.lock().unwrap();
        shown
            .windows(b"\x1b[?1006h".len())
            .any(|window| window == b"\x1b[?1006h")
            .then_some(())
            .ok_or_else(|| format!("no DECSET 1006 in {} bytes", shown.len()))
    })
    .await;
}

#[tokio::test]
async fn a_wheel_up_over_a_program_that_does_not_track_the_mouse_enters_copy_mode() {
    let _env = TMUX_ENV.lock().await;
    // Given an agent session running a shell, with the browser's client attached
    let tmux = PrivateTmux::started();
    let worktree = tempfile::tempdir().unwrap();
    let session_dir = tempfile::tempdir().unwrap();
    an_agent_session_in_tmux(
        worktree.path(),
        session_dir.path(),
        TMUX_SESSION,
        &["/bin/sh"],
    );
    let (_manager, client) = a_client_attached_to(worktree.path(), TMUX_SESSION).await;
    tmux.has_a_client_in(TMUX_SESSION).await;

    // When the browser reports one wheel notch up
    the_browser_sends(&client, SGR_WHEEL_UP);

    // Then tmux scrolls its own history: the pane is in copy-mode
    tmux.pane_is_in_copy_mode(TMUX_SESSION).await;
}

/// Regression guard: tmux hands the report on rather than taking it (it passes today too, because with
/// the mouse off tmux forwards the raw report as input; the browser just never sends one then).
#[tokio::test]
async fn a_wheel_up_over_a_program_that_tracks_the_mouse_reaches_the_program() {
    let _env = TMUX_ENV.lock().await;
    // Given an agent session whose program turns on SGR mouse tracking and records its input
    let tmux = PrivateTmux::started();
    let worktree = tempfile::tempdir().unwrap();
    let session_dir = tempfile::tempdir().unwrap();
    let received = worktree.path().join("received-input");
    let program = format!(
        r"printf '\033[?1000h\033[?1006h'; stty raw -echo; exec cat > '{}'",
        received.display()
    );
    an_agent_session_in_tmux(
        worktree.path(),
        session_dir.path(),
        TMUX_SESSION,
        &["/bin/sh", "-c", &program],
    );
    let (_manager, client) = a_client_attached_to(worktree.path(), TMUX_SESSION).await;
    tmux.has_a_client_in(TMUX_SESSION).await;
    eventually("the program to turn mouse tracking on", OBSERVE, || {
        (tmux.pane_format(TMUX_SESSION, "#{mouse_any_flag}") == "1")
            .then_some(())
            .ok_or_else(|| "the pane does not track the mouse yet".to_string())
    })
    .await;

    // When the browser reports one wheel notch up
    the_browser_sends(&client, SGR_WHEEL_UP);

    // Then the program reads a wheel-up report, and tmux stayed out of copy-mode
    eventually("the wheel report to reach the program", OBSERVE, || {
        let input = std::fs::read(&received).unwrap_or_default();
        input
            .windows(b"\x1b[<64;".len())
            .any(|window| window == b"\x1b[<64;")
            .then_some(())
            .ok_or_else(|| format!("the program read {:?}", String::from_utf8_lossy(&input)))
    })
    .await;
    assert_eq!(tmux.pane_format(TMUX_SESSION, "#{pane_in_mode}"), "0");
}

#[tokio::test]
async fn a_tmux_new_tab_that_creates_its_session_gives_it_tddys_options() {
    let _env = TMUX_ENV.lock().await;
    // Given no session by the tab's name
    let tmux = PrivateTmux::started();
    let worktree = tempfile::tempdir().unwrap();

    // When a tmux-new tab makes its session
    let created = ensure_tmux_new_tab_session(&this_os_user(), "my-tab", worktree.path())
        .expect("the session is made");

    // Then it was created, with the mouse on and 10,000 lines of history on its pane
    assert!(created);
    assert_eq!(tmux.session_option("my-tab", "mouse"), "mouse on");
    assert_eq!(tmux.pane_format("my-tab", "#{history_limit}"), "10000");
}

#[tokio::test]
async fn a_tmux_new_tab_on_an_existing_session_changes_nothing() {
    let _env = TMUX_ENV.lock().await;
    // Given the user's own session by the tab's name
    let tmux = PrivateTmux::started();
    let worktree = tempfile::tempdir().unwrap();
    tmux.a_users_own_session("my-tab");

    // When a tmux-new tab names it
    let created = ensure_tmux_new_tab_session(&this_os_user(), "my-tab", worktree.path())
        .expect("the existing session is accepted");

    // Then it was left as it was
    assert!(!created);
    assert_eq!(tmux.session_option("my-tab", "mouse"), "");
}
