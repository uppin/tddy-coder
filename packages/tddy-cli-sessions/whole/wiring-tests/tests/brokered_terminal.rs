//! A terminal the supervisor opens for another OS user is adopted by the session manager: its
//! output is read from the handed-over master, and its process exiting ends the terminal.
//!
//! The supervisor is a double of [`UserTerminals`] that opens a real PTY and hands its master over.

use std::os::fd::{FromRawFd, OwnedFd};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use tddy_cli_sessions::cli_session_manager::CliSessionManager;
use tddy_spawn_api::api::user_terminals::{UserTerminal, UserTerminalRequest, UserTerminals};
use tddy_task_handle::TaskStatus;
use tddy_testing_commons::wait::eventually_awaiting;

const SESSION: &str = "019fb0c1-brokered-terminal";

/// An OS user this test process is not, so its terminal is the supervisor's to open.
const ANOTHER_USER: &str = "tddy-another-user";

/// A safety net for the program to print and exit, not a prediction of how long it takes.
const OBSERVE: Duration = Duration::from_secs(10);

/// A supervisor that opens a PTY running a program which prints a greeting, waits for a line and
/// exits.
#[derive(Debug, Default)]
struct ASupervisorWithOneTerminal {
    child: Mutex<Option<Child>>,
}

fn open_pty_pair() -> (OwnedFd, OwnedFd) {
    let mut master: libc::c_int = -1;
    let mut slave: libc::c_int = -1;
    // SAFETY: valid out-pointers for `openpty`.
    let rc = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    assert_eq!(rc, 0, "openpty must succeed");
    // SAFETY: `openpty` returned two freshly owned file descriptors.
    unsafe { (OwnedFd::from_raw_fd(master), OwnedFd::from_raw_fd(slave)) }
}

#[async_trait]
impl UserTerminals for ASupervisorWithOneTerminal {
    fn supervisor_socket(&self) -> Option<PathBuf> {
        Some(PathBuf::from("/run/tddy/supervisor.sock"))
    }

    async fn open(&self, _request: UserTerminalRequest) -> anyhow::Result<UserTerminal> {
        let (master_fd, slave_fd) = open_pty_pair();
        let child = Command::new("/bin/sh")
            .args(["-c", "printf brokered-hello; read _line"])
            .stdin(Stdio::from(slave_fd.try_clone()?))
            .stdout(Stdio::from(slave_fd.try_clone()?))
            .stderr(Stdio::from(slave_fd))
            .spawn()?;
        let pid = child.id();
        *self.child.lock().unwrap() = Some(child);
        Ok(UserTerminal { pid, master_fd })
    }

    async fn wait_for_exit(&self, _pid: u32) -> TaskStatus {
        let mut child = self
            .child
            .lock()
            .unwrap()
            .take()
            .expect("a terminal is waited for once, after it was opened");
        let status = tokio::task::spawn_blocking(move || child.wait())
            .await
            .expect("the wait runs")
            .expect("the child is waited for");
        TaskStatus::Completed {
            exit_code: status.code(),
        }
    }

    async fn stop(&self, pid: u32) {
        // SAFETY: a plain kill(2) of the child this double spawned.
        unsafe { libc::kill(pid as i32, libc::SIGKILL) };
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_master_handed_over_by_the_supervisor_is_read_until_its_process_exits() {
    // Given a supervised host
    let worktree = tempfile::tempdir().unwrap();
    let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
        .with_pty_spawner(Arc::new(tddy_pty::NativePtySpawner));
    manager.set_user_terminals(Arc::new(ASupervisorWithOneTerminal::default()));

    // When a terminal is started for another OS user
    let terminal = manager
        .start_terminal(
            SESSION,
            worktree.path().to_path_buf(),
            "/bin/sh",
            Some(ANOTHER_USER),
        )
        .await
        .expect("the supervisor's terminal is adopted");

    // Then what its program prints is read from the master handed over
    eventually_awaiting("the greeting to be captured", OBSERVE, || async {
        let captured = terminal.capture.lock().unwrap().buffered_bytes().to_vec();
        if String::from_utf8_lossy(&captured).contains("brokered-hello") {
            Ok(())
        } else {
            Err(format!("captured {captured:?}"))
        }
    })
    .await;

    // And when the program exits, the terminal is no longer listed
    terminal
        .stdin_tx
        .send(bytes::Bytes::from_static(b"\n"))
        .expect("the terminal takes input");
    eventually_awaiting("the terminal to end", OBSERVE, || async {
        let listed = manager.list_terminals(SESSION).await.len();
        if listed == 0 {
            Ok(())
        } else {
            Err(format!("{listed} terminal(s) still listed"))
        }
    })
    .await;
}
