//! The library's VMs are listed as derived hosts of kind `vm`, usable only while running.
//!
//! Feature: docs/ft/vm/1-WIP/PRD-2026-12-04-host-roster-vm-lifecycle.md

mod vm_host_support;

use pretty_assertions::assert_eq;
use tddy_host_service_api::api::derived_hosts::DerivedHostSource;
use tddy_service_interface::proto::host::DerivedHostKind;
use tddy_vm::derived::VmDerivedHosts;
use vm_host_support::*;

#[tokio::test]
async fn library_vms_are_listed_as_vm_hosts_usable_only_while_running() {
    // Given
    let dir = tempfile::tempdir().unwrap();
    let processes = TheProcesses::default();
    let manager = a_manager(&dir, &processes, None);
    let source = VmDerivedHosts::new("laptop", manager.clone());

    // When
    let stopped = source.list("ada").await.expect("listed");
    manager.start(VM).await.expect("boots");
    let running = source.list("ada").await.expect("listed");

    // Then
    assert_eq!(stopped.len(), 1);
    assert_eq!(
        (stopped[0].id.as_str(), stopped[0].kind, stopped[0].usable),
        ("laptop/vm/build-box", DerivedHostKind::Vm as i32, false)
    );
    assert_eq!(stopped[0].unusable_reason, "the VM is stopped");
    assert!(running[0].usable, "a running VM is usable");
}
