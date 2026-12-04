//! A running VM's run record — `vm/<name>/run.json` beside its manifest, written when it boots and
//! removed when it stops — so a VM's state survives a daemon restart: at load, a record whose qemu
//! is still alive restores the VM as running (and stoppable through its monitor socket); one whose
//! qemu is gone reads stopped and is removed.
//!
//! Feature: docs/ft/vm/1-WIP/PRD-2026-12-04-host-roster-vm-lifecycle.md

use crate::registry::VmManager;
use crate::vm::VmError;

/// The run record's file name in a VM's dir.
pub const RUN_RECORD_FILE: &str = "run.json";

/// What a booted VM leaves behind to be found again.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VmRunRecord {
    pub pid: u32,
    pub monitor_socket: String,
    pub ssh_host_port: u16,
}

/// Whether a process is alive.
pub trait ProcessProbe: Send + Sync {
    fn is_alive(&self, pid: u32) -> bool;
}

/// [`ProcessProbe`] over `kill(pid, 0)`.
pub struct OsProcessProbe;

impl ProcessProbe for OsProcessProbe {
    fn is_alive(&self, pid: u32) -> bool {
        let _ = pid;
        todo!("TODO(vm-lifecycle): implement")
    }
}

impl VmManager {
    /// Reconcile every VM's run record with `probe`: alive → running (its handle restored), gone →
    /// stopped (the record removed). Answers how many VMs were restored as running.
    pub async fn reconcile_run_records(&self, probe: &dyn ProcessProbe) -> Result<usize, VmError> {
        let _ = probe;
        todo!("TODO(vm-lifecycle): implement")
    }

    /// The run record of `name`, when it has one.
    pub fn run_record(&self, name: &str) -> Option<VmRunRecord> {
        let _ = name;
        todo!("TODO(vm-lifecycle): implement")
    }
}
