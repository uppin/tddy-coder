//! A library VM as a host (`<parent>/vm/<name>`) with start and stop only. Start and stop run as
//! kept, `host`-labelled tasks: an info line per step ("booting <name>", "waiting for SSH on port
//! <p>", "<name> is running"; "powering down <name>", "<name> has stopped"), the boot error and the
//! last qemu stderr lines on failure. Stop waits (≤ [`STOP_WAIT`]) for the qemu process to exit and
//! reports failure past it without killing it.
//!
//! Feature: docs/ft/vm/1-WIP/PRD-2026-12-04-host-roster-vm-lifecycle.md

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tddy_host_service::host_lifecycle::{
    HostLifecycle, HostLifecycleCapabilities, HostLifecycleError, HostLifecycleKind,
    HostLifecycleState, StartedTask,
};
use tddy_task::TaskRegistry;

use crate::registry::VmManager;
use crate::run_record::ProcessProbe;

/// The kind segment of a VM host id.
pub const VM_HOST_SEGMENT: &str = "vm";

/// How long a stop waits for the qemu process to exit.
pub const STOP_WAIT: Duration = Duration::from_secs(120);

/// The host id of `vm_name` on the daemon `parent_instance_id`.
pub fn vm_host_id(parent_instance_id: &str, vm_name: &str) -> String {
    let _ = (parent_instance_id, vm_name);
    todo!("TODO(vm-lifecycle): implement")
}

/// One library VM's lifecycle.
pub struct VmHostLifecycle {
    host_id: String,
    vm_name: String,
    manager: Arc<VmManager>,
    probe: Arc<dyn ProcessProbe>,
    daemon_instance_id: String,
}

impl VmHostLifecycle {
    pub fn new(
        host_id: impl Into<String>,
        vm_name: impl Into<String>,
        manager: Arc<VmManager>,
        probe: Arc<dyn ProcessProbe>,
        daemon_instance_id: impl Into<String>,
    ) -> Self {
        Self {
            host_id: host_id.into(),
            vm_name: vm_name.into(),
            manager,
            probe,
            daemon_instance_id: daemon_instance_id.into(),
        }
    }
}

#[async_trait]
impl HostLifecycle for VmHostLifecycle {
    fn host_id(&self) -> &str {
        &self.host_id
    }

    fn capabilities(&self) -> HostLifecycleCapabilities {
        todo!("TODO(vm-lifecycle): implement")
    }

    async fn state(&self) -> Result<HostLifecycleState, HostLifecycleError> {
        let _ = (&self.vm_name, &self.manager);
        todo!("TODO(vm-lifecycle): implement")
    }

    async fn start(
        &self,
        tasks: &TaskRegistry,
        requested_by: &str,
    ) -> Result<StartedTask, HostLifecycleError> {
        let _ = (tasks, requested_by, &self.daemon_instance_id);
        todo!("TODO(vm-lifecycle): implement")
    }

    async fn stop(
        &self,
        tasks: &TaskRegistry,
        requested_by: &str,
    ) -> Result<StartedTask, HostLifecycleError> {
        let _ = (tasks, requested_by, &self.probe);
        todo!("TODO(vm-lifecycle): implement")
    }

    async fn set_shutdown(
        &self,
        at_unix_ms: u64,
    ) -> Result<HostLifecycleState, HostLifecycleError> {
        let _ = at_unix_ms;
        todo!("TODO(vm-lifecycle): implement")
    }

    async fn extend_shutdown(&self, by_ms: u64) -> Result<HostLifecycleState, HostLifecycleError> {
        let _ = by_ms;
        todo!("TODO(vm-lifecycle): implement")
    }

    async fn cancel_shutdown(&self) -> Result<HostLifecycleState, HostLifecycleError> {
        todo!("TODO(vm-lifecycle): implement")
    }
}

/// Resolves `<parent>/vm/<name>` ids to [`VmHostLifecycle`]s of this daemon's library.
pub struct VmLifecycleKind {
    manager: Arc<VmManager>,
    probe: Arc<dyn ProcessProbe>,
    daemon_instance_id: String,
}

impl VmLifecycleKind {
    pub fn new(
        manager: Arc<VmManager>,
        probe: Arc<dyn ProcessProbe>,
        daemon_instance_id: impl Into<String>,
    ) -> Self {
        Self {
            manager,
            probe,
            daemon_instance_id: daemon_instance_id.into(),
        }
    }
}

#[async_trait]
impl HostLifecycleKind for VmLifecycleKind {
    async fn resolve(
        &self,
        subject: &str,
        host_id: &str,
    ) -> Result<Arc<dyn HostLifecycle>, HostLifecycleError> {
        let _ = (
            subject,
            host_id,
            &self.manager,
            &self.probe,
            &self.daemon_instance_id,
        );
        todo!("TODO(vm-lifecycle): implement")
    }
}
