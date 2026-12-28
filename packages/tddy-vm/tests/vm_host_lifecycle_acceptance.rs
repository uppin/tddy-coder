//! A library VM as a host: start and stop run as kept `host`-labelled tasks with progress lines;
//! a failed boot fails the task with the error; stop ends when the qemu process is gone; only
//! start and stop are advertised, every schedule operation refused.
//!
//! Feature: docs/ft/vm/1-WIP/PRD-2026-12-04-host-roster-vm-lifecycle.md

mod vm_host_support;

use std::sync::Arc;
use std::time::Duration;

use pretty_assertions::assert_eq;
use tddy_host_service::host_lifecycle::{
    HostLifecycle, HostLifecycleCapabilities, HostLifecycleError, HostPower, HOST_START_TASK_KIND,
};
use tddy_task_api::api::Tasks;
use tddy_task_api::api::{Retention, TaskHandle, TaskStatus, LABEL_HOST};
use tddy_task_contract::MemTasks;
use tddy_task_handle::LogStream;
use tddy_vm::host_lifecycle::{vm_host_id, VmHostLifecycle};
use tddy_vm::ProcessProbe;
use vm_host_support::*;

const WAIT: Duration = Duration::from_secs(30);

fn the_build_box(manager: Arc<tddy_vm::VmManager>, processes: &TheProcesses) -> VmHostLifecycle {
    VmHostLifecycle::new(
        vm_host_id("laptop", VM),
        VM,
        manager,
        Arc::new(processes.clone()),
        "laptop",
    )
}

async fn wait_terminal(handle: &TaskHandle) -> TaskStatus {
    // Polls on the deadline rather than awaiting one watch wake: under the parallel load of a
    // full test binary the single wake of a watch send can be delivered seconds late, long
    // after the body has finished.
    tokio::time::timeout(WAIT, async {
        loop {
            let status = handle.status();
            if status.is_terminal() {
                return status;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the task ends")
}

fn lines_of(handle: &TaskHandle, stream: LogStream) -> Vec<String> {
    handle
        .log()
        .expect("a log")
        .read(0, 100)
        .lines
        .into_iter()
        .filter(|l| l.stream == stream)
        .map(|l| l.text)
        .collect()
}

#[tokio::test]
async fn starting_a_vm_host_returns_a_task_whose_log_shows_boot_progress_and_ends_completed() {
    // Given
    let dir = tempfile::tempdir().unwrap();
    let processes = TheProcesses::default();
    let build_box = the_build_box(a_manager(&dir, &processes, None), &processes);
    let registry = MemTasks::new();

    // When
    let started = build_box
        .start(&registry, "orchestrator-1")
        .await
        .expect("the start is accepted");
    let task = registry.get(&started.task_id).await.expect("registered");
    let end = wait_terminal(&task).await;

    // Then
    assert_eq!(vm_host_id("laptop", VM), "laptop/vm/build-box");
    assert_eq!(
        (task.kind.as_str(), task.retention()),
        (HOST_START_TASK_KIND, Retention::Kept)
    );
    assert_eq!(task.labels().get(LABEL_HOST), Some("laptop/vm/build-box"));
    assert_eq!(
        lines_of(&task, LogStream::Info),
        vec![
            "booting build-box",
            "waiting for SSH on port 2222",
            "build-box is running"
        ]
    );
    assert_eq!(end, TaskStatus::Completed { exit_code: Some(0) });
    assert_eq!(
        build_box.state().await.expect("state").power,
        HostPower::Running
    );
}

#[tokio::test]
async fn a_failed_boot_fails_the_task_with_the_boot_error() {
    // Given
    let dir = tempfile::tempdir().unwrap();
    let processes = TheProcesses::default();
    let build_box = the_build_box(
        a_manager(&dir, &processes, Some("qemu: could not open disk image")),
        &processes,
    );
    let registry = MemTasks::new();

    // When
    let started = build_box
        .start(&registry, "orchestrator-1")
        .await
        .expect("the start is accepted");
    let task = registry.get(&started.task_id).await.expect("registered");
    let end = wait_terminal(&task).await;

    // Then
    match end {
        TaskStatus::Failed { message } => {
            assert!(message.contains("could not open disk image"), "{message}")
        }
        other => panic!("expected a failed task, got {other:?}"),
    }
    assert!(lines_of(&task, LogStream::Stderr)
        .iter()
        .any(|l| l.contains("could not open disk image")));
}

#[tokio::test]
async fn stopping_a_vm_host_returns_a_task_that_ends_when_its_process_is_gone() {
    // Given — running
    let dir = tempfile::tempdir().unwrap();
    let processes = TheProcesses::default();
    let manager = a_manager(&dir, &processes, None);
    manager.start(VM).await.expect("boots");
    let build_box = the_build_box(manager, &processes);
    let registry = MemTasks::new();

    // When
    let stopped = build_box
        .stop(&registry, "orchestrator-1")
        .await
        .expect("the stop is accepted");
    let task = registry.get(&stopped.task_id).await.expect("registered");
    let end = wait_terminal(&task).await;

    // Then
    assert_eq!(end, TaskStatus::Completed { exit_code: Some(0) });
    assert!(!processes.is_alive(PID), "the qemu process is gone");
    assert_eq!(
        lines_of(&task, LogStream::Info),
        vec!["powering down build-box", "build-box has stopped"]
    );
    assert_eq!(
        build_box.state().await.expect("state").power,
        HostPower::Stopped
    );
}

#[tokio::test]
async fn a_vm_host_advertises_start_and_stop_and_refuses_every_schedule_operation() {
    // Given
    let dir = tempfile::tempdir().unwrap();
    let processes = TheProcesses::default();
    let build_box = the_build_box(a_manager(&dir, &processes, None), &processes);

    // When
    let capabilities = build_box.capabilities();
    let refusals = [
        build_box
            .set_shutdown(1_796_400_000_000)
            .await
            .expect_err("no schedule"),
        build_box
            .extend_shutdown(3_600_000)
            .await
            .expect_err("no schedule"),
        build_box.cancel_shutdown().await.expect_err("no schedule"),
    ];

    // Then
    assert_eq!(capabilities, HostLifecycleCapabilities::START_STOP);
    for refused in refusals {
        match refused {
            HostLifecycleError::Unsupported { reason, .. } => {
                assert_eq!(reason, "local VMs have no scheduled shutdown")
            }
            other => panic!("expected Unsupported, got {other:?}"),
        }
    }
}
