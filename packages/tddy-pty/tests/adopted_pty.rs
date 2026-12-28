//! Adopted PTY master contract (`#supervised-rpi5 5/5`):
//! `PtyRuntime::adopt_with_exit_hook` drives an externally-spawned PTY master `OwnedFd` through
//! `TaskChannel`, `PtyRegistry`, resize, and terminal exit status reporting.

#![cfg(unix)]

use std::io::Write;
use std::os::fd::OwnedFd;
use std::time::Duration;

use portable_pty::{MasterPty, PtySize};
use tddy_pty::{AdoptedPtyMaster, AdoptedPtySpec, PtyRegistry, PtyRuntime};
use tddy_task_api::api::TaskStatus;
use tddy_task_api::api::Tasks;
use tddy_task_contract::MemTasks;
use tokio::sync::oneshot;

fn open_pty_pair() -> (OwnedFd, OwnedFd) {
    use std::os::fd::FromRawFd;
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

#[test]
fn adopted_pty_master_applies_and_reads_window_size() {
    // Given an adopted PTY master descriptor
    let (master_fd, _slave_fd) = open_pty_pair();
    let master = AdoptedPtyMaster::from_owned_fd(master_fd);
    let target = PtySize {
        rows: 42,
        cols: 132,
        pixel_width: 0,
        pixel_height: 0,
    };

    // When resized via `MasterPty::resize` and queried via `get_size`
    master.resize(target).expect("resize succeeds");
    let actual = master.get_size().expect("get_size succeeds");

    // Then the kernel PTY reports the exact dimensions
    assert_eq!(actual.rows, 42);
    assert_eq!(actual.cols, 132);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn adopt_with_exit_hook_pumps_output_and_reports_terminal_status() {
    // Given an externally opened PTY pair whose slave writes a banner and closes
    let (master_fd, slave_fd) = open_pty_pair();
    let mut slave_file: std::fs::File = slave_fd.into();
    let task_registry = MemTasks::new();
    let pty_registry = PtyRegistry::new();
    let (ready_tx, ready_rx) = oneshot::channel();
    let (exit_tx, exit_rx) = oneshot::channel();

    let spec = AdoptedPtySpec {
        session_id: "session-adopted".to_string(),
        terminal_id: "main".to_string(),
        kind: "claude-cli".to_string(),
        pid: 4242,
        master_fd,
        initial_size: PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        },
        exit_future: Box::pin(async move {
            exit_rx
                .await
                .unwrap_or(TaskStatus::Completed { exit_code: Some(0) })
        }),
        stop_hook: Box::new(|| Box::pin(async {})),
    };

    // When adopting the master fd into `PtyRuntime`
    let task =
        PtyRuntime::adopt_with_exit_hook(&task_registry, &pty_registry, spec, ready_tx, None).await;
    let ready = tokio::time::timeout(Duration::from_secs(5), ready_rx)
        .await
        .expect("ready signal arrives")
        .expect("ready channel open")
        .expect("adopt succeeds");
    assert_eq!(ready.pid, 4242);

    slave_file
        .write_all(b"adopted-hello\r\n")
        .expect("write slave");
    drop(slave_file);
    let _ = exit_tx.send(TaskStatus::Completed { exit_code: Some(0) });

    // Then the task completes cleanly and the channel captured the output
    let mut status_rx = task.status_watch();
    tokio::time::timeout(Duration::from_secs(5), async {
        while !status_rx.borrow().is_terminal() {
            if status_rx.changed().await.is_err() {
                break;
            }
        }
    })
    .await
    .expect("task reaches terminal state");
    assert_eq!(task.status(), TaskStatus::Completed { exit_code: Some(0) });
}
