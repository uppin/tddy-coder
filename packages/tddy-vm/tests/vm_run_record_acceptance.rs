//! A VM's run record makes its state survive a daemon restart: a reloaded manager whose VM's qemu is
//! still alive reads it running and can stop it; one whose qemu is gone reads it stopped and drops
//! the record.
//!
//! Feature: docs/ft/vm/1-WIP/PRD-2026-12-04-host-roster-vm-lifecycle.md

mod vm_host_support;

use pretty_assertions::assert_eq;
use tddy_vm::{ProcessProbe, VmRunRecord, VmState, RUN_RECORD_FILE};
use vm_host_support::*;

#[tokio::test]
async fn a_reloaded_manager_whose_vm_process_is_alive_reads_running_and_stops_cleanly() {
    // Given — booted by one manager, which then goes away
    let dir = tempfile::tempdir().unwrap();
    let processes = TheProcesses::default();
    a_manager(&dir, &processes, None)
        .start(VM)
        .await
        .expect("boots");

    // When — a new manager over the same library reconciles
    let reloaded = a_manager(&dir, &processes, None);
    let restored = reloaded
        .reconcile_run_records(&processes)
        .await
        .expect("reconciles");

    // Then
    assert_eq!(restored, 1);
    assert_eq!(reloaded.status(VM).await.expect("status"), VmState::Running);
    assert_eq!(
        reloaded.run_record(VM),
        Some(VmRunRecord {
            pid: PID,
            monitor_socket: "/tmp/tddy-test-monitor.sock".to_string(),
            ssh_host_port: 2222
        })
    );
    reloaded.stop(VM).await.expect("the restored VM stops");
    assert!(!processes.is_alive(PID));
}

#[tokio::test]
async fn a_reloaded_manager_whose_vm_process_is_gone_reads_stopped_and_removes_the_record() {
    // Given — booted, then its qemu died while no daemon ran
    let dir = tempfile::tempdir().unwrap();
    let processes = TheProcesses::default();
    a_manager(&dir, &processes, None)
        .start(VM)
        .await
        .expect("boots");
    processes.0.lock().unwrap().remove(&PID);

    // When
    let reloaded = a_manager(&dir, &processes, None);
    let restored = reloaded
        .reconcile_run_records(&processes)
        .await
        .expect("reconciles");

    // Then
    assert_eq!(restored, 0);
    assert_eq!(reloaded.status(VM).await.expect("status"), VmState::Stopped);
    assert_eq!(reloaded.run_record(VM), None);
    assert!(
        !dir.path()
            .join("vm")
            .join(VM)
            .join(RUN_RECORD_FILE)
            .exists(),
        "the record is removed"
    );
}
