//! A library VM as a host (`<parent>/vm/<name>`) with start and stop only. Start and stop run as
//! kept, `host`-labelled tasks: an info line per step ("booting <name>", "waiting for SSH on port
//! <p>", "<name> is running"; "powering down <name>", "<name> has stopped"), the boot error and the
//! last qemu stderr lines on failure. Stop waits (≤ [`STOP_WAIT`]) for the qemu process to exit and
//! reports failure past it without killing it.
//!
//! Feature: docs/ft/vm/1-WIP/PRD-2026-12-04-host-roster-vm-lifecycle.md

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use tddy_host_service::host_lifecycle::{
    HostLifecycle, HostLifecycleCapabilities, HostLifecycleError, HostLifecycleKind,
    HostLifecycleState, HostPower, LifecycleOp, StartedTask, HOST_START_TASK_KIND,
    HOST_STOP_TASK_KIND,
};
use tddy_task::{
    LogStream, Retention, TaskBody, TaskContext, TaskLabels, TaskRegistry, TaskSpec, TaskStatus,
    LABEL_HOST,
};

use crate::qemu::QemuVmArgs;
use crate::registry::{VmManager, VmState};
use crate::run_record::ProcessProbe;
use crate::vm::VmError;

/// The kind segment of a VM host id.
pub const VM_HOST_SEGMENT: &str = "vm";

/// How long a stop waits for the qemu process to exit.
pub const STOP_WAIT: Duration = Duration::from_secs(120);

/// When a stop polls the qemu process while waiting for it to exit.
const STOP_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// Why every schedule operation is refused: local VMs have no scheduled shutdown.
const NO_SCHEDULED_SHUTDOWN: &str = "local VMs have no scheduled shutdown";

/// The host id of `vm_name` on the daemon `parent_instance_id`.
pub fn vm_host_id(parent_instance_id: &str, vm_name: &str) -> String {
    format!("{parent_instance_id}/{VM_HOST_SEGMENT}/{vm_name}")
}

/// Now, as the `observed_unix_ms` a state answer carries.
fn observed_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// A kept, `host`-labelled [`TaskSpec`] for `requested_by` running `kind`.
fn host_task_spec(host_id: &str, kind: &str, requested_by: &str) -> TaskSpec {
    TaskSpec {
        kind: kind.to_string(),
        session_id: requested_by.to_string(),
        labels: TaskLabels(BTreeMap::from([(
            LABEL_HOST.to_string(),
            host_id.to_string(),
        )])),
        retention: Retention::Kept,
        channels: vec![],
        with_log: true,
    }
}

/// Boots the VM, narrating each step on the task's info log.
struct VmStartBody {
    vm_name: String,
    ssh_host_port: u16,
    image_path: Option<String>,
    manager: Arc<VmManager>,
}

/// The last up to 10 non-empty lines of the emulator's stderr log for `image_path`.
///
/// Empty when there is no readable log: a missing file, an unreadable file, or a log
/// with no non-empty lines all read back as nothing extra.
fn stderr_log_tail(image_path: &str) -> Vec<String> {
    let path = QemuVmArgs::console_stderr_log_path(image_path);
    let Ok(contents) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let lines: Vec<String> = contents
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_string)
        .collect();
    let skip = lines.len().saturating_sub(10);
    lines[skip..].to_vec()
}

#[async_trait]
impl TaskBody for VmStartBody {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        if let Some(log) = ctx.log() {
            log.append(LogStream::Info, &format!("booting {}", self.vm_name));
            log.append(
                LogStream::Info,
                &format!("waiting for SSH on port {}", self.ssh_host_port),
            );
        }
        match self.manager.start(&self.vm_name).await {
            Ok(()) => {
                if let Some(log) = ctx.log() {
                    log.append(LogStream::Info, &format!("{} is running", self.vm_name));
                }
                TaskStatus::Completed { exit_code: Some(0) }
            }
            Err(error) => {
                if let Some(log) = ctx.log() {
                    log.append(LogStream::Stderr, &error.to_string());
                    if let Some(image_path) = self.image_path.as_deref() {
                        for line in stderr_log_tail(image_path) {
                            log.append(LogStream::Stderr, &line);
                        }
                    }
                }
                TaskStatus::Failed {
                    message: error.to_string(),
                }
            }
        }
    }
}

/// Powers the VM down, then waits (≤ [`STOP_WAIT`]) for its qemu process to exit.
struct VmStopBody {
    vm_name: String,
    pid: Option<u32>,
    manager: Arc<VmManager>,
    probe: Arc<dyn ProcessProbe>,
}

#[async_trait]
impl TaskBody for VmStopBody {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        if let Some(log) = ctx.log() {
            log.append(LogStream::Info, &format!("powering down {}", self.vm_name));
        }
        if let Err(error) = self.manager.stop(&self.vm_name).await {
            if let Some(log) = ctx.log() {
                log.append(LogStream::Stderr, &error.to_string());
            }
            return TaskStatus::Failed {
                message: error.to_string(),
            };
        }
        if let Some(pid) = self.pid {
            let deadline = tokio::time::Instant::now() + STOP_WAIT;
            loop {
                if !self.probe.is_alive(pid) {
                    break;
                }
                if tokio::time::Instant::now() >= deadline {
                    return TaskStatus::Failed {
                        message: format!(
                            "{} did not stop within {}s",
                            self.vm_name,
                            STOP_WAIT.as_secs()
                        ),
                    };
                }
                tokio::time::sleep(STOP_POLL_INTERVAL).await;
            }
        }
        if let Some(log) = ctx.log() {
            log.append(LogStream::Info, &format!("{} has stopped", self.vm_name));
        }
        TaskStatus::Completed { exit_code: Some(0) }
    }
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
        HostLifecycleCapabilities::START_STOP
    }

    async fn state(&self) -> Result<HostLifecycleState, HostLifecycleError> {
        let power = match self.manager.status(&self.vm_name).await {
            Ok(VmState::Running) => HostPower::Running,
            Ok(VmState::Booting) => HostPower::Starting,
            Ok(VmState::Defined) | Ok(VmState::Stopped) => HostPower::Stopped,
            Ok(VmState::Error(reason)) => HostPower::Failed(reason),
            Err(VmError::NotFound(_)) => {
                return Err(HostLifecycleError::UnknownHost(self.host_id.clone()));
            }
            Err(error) => return Err(HostLifecycleError::Rejected(error.to_string())),
        };
        Ok(HostLifecycleState {
            host_id: self.host_id.clone(),
            power,
            shutdown_at_unix_ms: None,
            capabilities: self.capabilities(),
            observed_unix_ms: observed_unix_ms(),
        })
    }

    async fn start(
        &self,
        tasks: &TaskRegistry,
        requested_by: &str,
    ) -> Result<StartedTask, HostLifecycleError> {
        let (ssh_host_port, image_path) = self
            .manager
            .list()
            .await
            .into_iter()
            .find(|(spec, _)| spec.name == self.vm_name)
            .map(|(spec, _)| (spec.ssh_host_port, spec.image_path.clone()))
            .ok_or_else(|| HostLifecycleError::UnknownHost(self.host_id.clone()))?;
        let body = VmStartBody {
            vm_name: self.vm_name.clone(),
            ssh_host_port,
            image_path,
            manager: Arc::clone(&self.manager),
        };
        let handle = tasks
            .spawn_with(
                body,
                host_task_spec(&self.host_id, HOST_START_TASK_KIND, requested_by),
            )
            .await;
        Ok(StartedTask {
            task_id: handle.id.clone(),
            daemon_instance_id: self.daemon_instance_id.clone(),
        })
    }

    async fn stop(
        &self,
        tasks: &TaskRegistry,
        requested_by: &str,
    ) -> Result<StartedTask, HostLifecycleError> {
        let pid = self
            .manager
            .run_record(&self.vm_name)
            .map(|record| record.pid);
        let body = VmStopBody {
            vm_name: self.vm_name.clone(),
            pid,
            manager: Arc::clone(&self.manager),
            probe: Arc::clone(&self.probe),
        };
        let handle = tasks
            .spawn_with(
                body,
                host_task_spec(&self.host_id, HOST_STOP_TASK_KIND, requested_by),
            )
            .await;
        Ok(StartedTask {
            task_id: handle.id.clone(),
            daemon_instance_id: self.daemon_instance_id.clone(),
        })
    }

    async fn set_shutdown(
        &self,
        at_unix_ms: u64,
    ) -> Result<HostLifecycleState, HostLifecycleError> {
        let _ = at_unix_ms;
        Err(HostLifecycleError::Unsupported {
            op: LifecycleOp::SetShutdown,
            reason: NO_SCHEDULED_SHUTDOWN.to_string(),
        })
    }

    async fn extend_shutdown(&self, by_ms: u64) -> Result<HostLifecycleState, HostLifecycleError> {
        let _ = by_ms;
        Err(HostLifecycleError::Unsupported {
            op: LifecycleOp::ExtendShutdown,
            reason: NO_SCHEDULED_SHUTDOWN.to_string(),
        })
    }

    async fn cancel_shutdown(&self) -> Result<HostLifecycleState, HostLifecycleError> {
        Err(HostLifecycleError::Unsupported {
            op: LifecycleOp::CancelShutdown,
            reason: NO_SCHEDULED_SHUTDOWN.to_string(),
        })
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
        let _ = subject;
        let parts: Vec<&str> = host_id.split('/').collect();
        let name = if parts.len() == 3 && parts[1] == VM_HOST_SEGMENT && !parts[2].is_empty() {
            parts[2]
        } else {
            return Err(HostLifecycleError::UnknownHost(host_id.to_string()));
        };
        Ok(Arc::new(VmHostLifecycle::new(
            host_id,
            name,
            Arc::clone(&self.manager),
            Arc::clone(&self.probe),
            self.daemon_instance_id.clone(),
        )))
    }
}
