//! A running VM's run record — `vm/<name>/run.json` beside its manifest, written when it boots and
//! removed when it stops — so a VM's state survives a daemon restart: at load, a record whose qemu
//! is still alive restores the VM as running (and stoppable through its monitor socket); one whose
//! qemu is gone reads stopped and is removed.
//!
//! Feature: docs/ft/vm/1-WIP/PRD-2026-12-04-host-roster-vm-lifecycle.md

use crate::qemu::QemuVmArgs;
use crate::registry::{VmManager, VmState};
use crate::vm::{RunningVm, VmError, VmLogin};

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
        #[cfg(unix)]
        {
            // SAFETY: signal 0 performs no action on the target beyond existence and
            // permission checks; `pid` comes from our own run record.
            let ret = unsafe { libc::kill(pid as libc::pid_t, 0) };
            if ret == 0 {
                return true;
            }
            matches!(
                std::io::Error::last_os_error().raw_os_error(),
                Some(errno) if errno == libc::EPERM
            )
        }
        #[cfg(not(unix))]
        {
            let _ = pid;
            false
        }
    }
}

impl VmManager {
    /// Reconcile every VM's run record with `probe`: alive → running (its handle restored), gone →
    /// stopped (the record removed). Answers how many VMs were restored as running.
    pub async fn reconcile_run_records(&self, probe: &dyn ProcessProbe) -> Result<usize, VmError> {
        let mut restored = 0;
        let mut vms = self.vms.lock().await;
        // Snapshot the names first: restoring a handle needs `run_manifest_for`, which
        // borrows `self` while `vms` is held, so no per-entry map lookup can be avoided —
        // but the name list keeps the loop independent of map mutation.
        let names: Vec<String> = vms.keys().cloned().collect();
        for name in &names {
            let record = self.run_record(name);
            let Some(record) = record else {
                continue;
            };
            let (spec, handle) = vms
                .get_mut(name)
                .ok_or_else(|| VmError::NotFound(name.clone()))?;
            if probe.is_alive(record.pid) {
                let manifest = self.run_manifest_for(spec)?;
                handle.state = VmState::Running;
                handle.running = Some(RunningVm {
                    ssh_host_port: record.ssh_host_port,
                    monitor_socket: record.monitor_socket.clone(),
                    pid: record.pid,
                    login: VmLogin {
                        username: manifest.login.username.clone(),
                        private_key_path: manifest.login.ssh_private_key.clone(),
                    },
                });
                restored += 1;
            } else {
                handle.state = VmState::Stopped;
                handle.running = None;
                self.remove_run_record(name);
            }
        }
        Ok(restored)
    }

    /// The run record of `name`, when it has one.
    pub fn run_record(&self, name: &str) -> Option<VmRunRecord> {
        let path = self.run_record_path(name);
        let json = self.fs.read_to_string(&path).ok()?;
        serde_json::from_str(&json).ok()
    }

    /// The last up to `max_lines` non-empty lines of the emulator's stderr log for
    /// `image_path`, read through the filesystem port.
    ///
    /// Empty when there is no readable log: a missing file, an unreadable file, or a
    /// log with no non-empty lines all read back as nothing extra.
    pub fn boot_stderr_tail(&self, image_path: &str, max_lines: usize) -> Vec<String> {
        let path = QemuVmArgs::console_stderr_log_path(image_path);
        let Ok(contents) = self.fs.read_to_string(&path) else {
            return Vec::new();
        };
        let lines: Vec<String> = contents
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(str::to_string)
            .collect();
        let skip = lines.len().saturating_sub(max_lines);
        lines[skip..].to_vec()
    }
}
