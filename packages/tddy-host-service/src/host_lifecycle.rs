//! The host lifecycle port: which operations a host supports (start, stop, and setting, extending
//! or cancelling a scheduled shutdown), its power state and scheduled shutdown time, and the
//! operations themselves — each refused with a reason when the host does not support it.
//!
//! A host id names its kind: `<parent>/coder/<account>/<owner>/<ws>`, `<parent>/ssh/<alias>`,
//! `<parent>/vm/<name>` (registered by `tddy-vm`), or a bare daemon instance id. `HostLifecycles`
//! resolves an id to its kind's provider; a daemon host and an SSH host get [`NoLifecycle`].
//!
//! Start and stop run as kept, `host`-labelled tddy tasks ([`HOST_START_TASK_KIND`],
//! [`HOST_STOP_TASK_KIND`]) and answer the task's id.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-coder-lifecycle.md

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use tddy_task::{TaskId, TaskRegistry};

/// The kind of a host-start task.
pub const HOST_START_TASK_KIND: &str = "host_start";

/// The kind of a host-stop task.
pub const HOST_STOP_TASK_KIND: &str = "host_stop";

/// Which lifecycle operations a host supports.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HostLifecycleCapabilities {
    pub start: bool,
    pub stop: bool,
    pub set_shutdown: bool,
    pub extend_shutdown: bool,
    pub cancel_shutdown: bool,
}

impl HostLifecycleCapabilities {
    /// No operation: a daemon host, an SSH host.
    pub const NONE: Self = Self {
        start: false,
        stop: false,
        set_shutdown: false,
        extend_shutdown: false,
        cancel_shutdown: false,
    };

    /// Start and stop only: a local VM, a Coder workspace before scheduling is served.
    pub const START_STOP: Self = Self {
        start: true,
        stop: true,
        set_shutdown: false,
        extend_shutdown: false,
        cancel_shutdown: false,
    };

    /// Every operation: a Coder workspace — start and stop plus setting, extending and
    /// cancelling its scheduled shutdown.
    pub const ALL_OPS: Self = Self {
        start: true,
        stop: true,
        set_shutdown: true,
        extend_shutdown: true,
        cancel_shutdown: true,
    };
}

/// A host's power state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostPower {
    Running,
    Stopped,
    Starting,
    Stopping,
    /// The provider's own words for why.
    Failed(String),
    /// A state the provider reported that maps to none of the above, in its own words.
    Unknown(String),
}

/// A host's lifecycle as last observed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostLifecycleState {
    pub host_id: String,
    pub power: HostPower,
    /// When the host is scheduled to shut down.
    pub shutdown_at_unix_ms: Option<u64>,
    pub capabilities: HostLifecycleCapabilities,
    pub observed_unix_ms: u64,
}

/// A lifecycle operation, as a refusal names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleOp {
    Start,
    Stop,
    SetShutdown,
    ExtendShutdown,
    CancelShutdown,
}

/// Why a lifecycle call did not happen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostLifecycleError {
    /// The host does not support `op` at all.
    Unsupported {
        op: LifecycleOp,
        reason: String,
    },
    /// The host supports `op`, but not in its current state.
    NotApplicable {
        op: LifecycleOp,
        reason: String,
    },
    Unreachable(String),
    /// The provider refused, in its own words.
    Rejected(String),
    UnknownHost(String),
}

impl std::fmt::Display for HostLifecycleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsupported { reason, .. } | Self::NotApplicable { reason, .. } => {
                f.write_str(reason)
            }
            Self::Unreachable(why) => write!(f, "the host is unreachable: {why}"),
            Self::Rejected(why) => f.write_str(why),
            Self::UnknownHost(id) => write!(f, "unknown host {id}"),
        }
    }
}

impl std::error::Error for HostLifecycleError {}

/// The task a start or stop runs as, and the daemon that holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartedTask {
    pub task_id: TaskId,
    pub daemon_instance_id: String,
}

/// One host's lifecycle.
#[async_trait]
pub trait HostLifecycle: Send + Sync {
    fn host_id(&self) -> &str;
    fn capabilities(&self) -> HostLifecycleCapabilities;
    async fn state(&self) -> Result<HostLifecycleState, HostLifecycleError>;
    /// Start the host as a kept task recorded for `requested_by` (a session id).
    async fn start(
        &self,
        tasks: &TaskRegistry,
        requested_by: &str,
    ) -> Result<StartedTask, HostLifecycleError>;
    /// Stop the host as a kept task recorded for `requested_by`.
    async fn stop(
        &self,
        tasks: &TaskRegistry,
        requested_by: &str,
    ) -> Result<StartedTask, HostLifecycleError>;
    /// Schedule the host to shut down at `at_unix_ms`; answers the state after the change.
    async fn set_shutdown(
        &self,
        at_unix_ms: u64,
    ) -> Result<HostLifecycleState, HostLifecycleError> {
        let _ = at_unix_ms;
        Err(no_scheduled_shutdown(LifecycleOp::SetShutdown))
    }
    /// Move the scheduled shutdown `by_ms` later; answers the state after the change.
    async fn extend_shutdown(&self, by_ms: u64) -> Result<HostLifecycleState, HostLifecycleError> {
        let _ = by_ms;
        Err(no_scheduled_shutdown(LifecycleOp::ExtendShutdown))
    }
    /// Cancel the scheduled shutdown; answers the state after the change.
    async fn cancel_shutdown(&self) -> Result<HostLifecycleState, HostLifecycleError> {
        Err(no_scheduled_shutdown(LifecycleOp::CancelShutdown))
    }
}

fn no_scheduled_shutdown(op: LifecycleOp) -> HostLifecycleError {
    HostLifecycleError::Unsupported {
        op,
        reason: "this host has no scheduled shutdown".to_string(),
    }
}

/// Resolves a host id to its lifecycle, for the person `subject` (whose credentials it uses).
#[async_trait]
pub trait HostLifecycleResolver: Send + Sync {
    async fn resolve(
        &self,
        subject: &str,
        host_id: &str,
    ) -> Result<Arc<dyn HostLifecycle>, HostLifecycleError>;
}

/// The provider of one host kind (the id's second segment, e.g. `vm`).
#[async_trait]
pub trait HostLifecycleKind: Send + Sync {
    async fn resolve(
        &self,
        subject: &str,
        host_id: &str,
    ) -> Result<Arc<dyn HostLifecycle>, HostLifecycleError>;
}

/// The kind segment of a host id: `"coder"`, `"ssh"`, `"vm"`, … — `None` for a bare daemon id.
pub fn host_kind_of(host_id: &str) -> Option<&str> {
    host_id.split('/').nth(1)
}

/// The daemon a host id belongs to: its first segment (a daemon host is its own parent).
pub fn parent_instance_of(host_id: &str) -> &str {
    host_id.split('/').next().unwrap_or(host_id)
}

/// Milliseconds since the Unix epoch; 0 when the clock is before it.
fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// The resolver: Coder ids to the Coder provider, registered kinds to theirs, daemon and SSH ids to
/// [`NoLifecycle`].
pub struct HostLifecycles {
    coder: Arc<dyn HostLifecycleKind>,
    kinds: BTreeMap<&'static str, Arc<dyn HostLifecycleKind>>,
}

impl HostLifecycles {
    /// A resolver whose Coder ids go to `coder` (usually a [`crate::coder_lifecycle::CoderLifecycleKind`]).
    pub fn new(coder: Arc<dyn HostLifecycleKind>) -> Self {
        Self {
            coder,
            kinds: BTreeMap::new(),
        }
    }

    /// Register the provider of another host kind.
    #[must_use]
    pub fn with_kind_provider(
        mut self,
        kind: &'static str,
        provider: Arc<dyn HostLifecycleKind>,
    ) -> Self {
        self.kinds.insert(kind, provider);
        self
    }
}

#[async_trait]
impl HostLifecycleResolver for HostLifecycles {
    async fn resolve(
        &self,
        subject: &str,
        host_id: &str,
    ) -> Result<Arc<dyn HostLifecycle>, HostLifecycleError> {
        match host_kind_of(host_id) {
            Some("coder") => self.coder.resolve(subject, host_id).await,
            Some("ssh") => Ok(Arc::new(NoLifecycle::new(
                host_id,
                "SSH hosts have no lifecycle",
            ))),
            Some(kind) => match self.kinds.get(kind) {
                Some(provider) => provider.resolve(subject, host_id).await,
                None => Err(HostLifecycleError::UnknownHost(host_id.to_string())),
            },
            None => Ok(Arc::new(NoLifecycle::new(
                host_id,
                "a tddy daemon host has no lifecycle",
            ))),
        }
    }
}

/// The lifecycle of a host that has none: it supports no operation and refuses each, naming its kind.
pub struct NoLifecycle {
    host_id: String,
    /// e.g. "SSH hosts have no lifecycle", "a tddy daemon host has no lifecycle".
    reason: String,
}

impl NoLifecycle {
    pub fn new(host_id: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            host_id: host_id.into(),
            reason: reason.into(),
        }
    }
}

#[async_trait]
impl HostLifecycle for NoLifecycle {
    fn host_id(&self) -> &str {
        &self.host_id
    }

    fn capabilities(&self) -> HostLifecycleCapabilities {
        HostLifecycleCapabilities::NONE
    }

    async fn state(&self) -> Result<HostLifecycleState, HostLifecycleError> {
        Ok(HostLifecycleState {
            host_id: self.host_id.clone(),
            power: HostPower::Unknown(self.reason.clone()),
            shutdown_at_unix_ms: None,
            capabilities: HostLifecycleCapabilities::NONE,
            observed_unix_ms: now_unix_ms(),
        })
    }

    async fn start(
        &self,
        tasks: &TaskRegistry,
        requested_by: &str,
    ) -> Result<StartedTask, HostLifecycleError> {
        let _ = (tasks, requested_by);
        Err(HostLifecycleError::Unsupported {
            op: LifecycleOp::Start,
            reason: self.reason.clone(),
        })
    }

    async fn stop(
        &self,
        tasks: &TaskRegistry,
        requested_by: &str,
    ) -> Result<StartedTask, HostLifecycleError> {
        let _ = (tasks, requested_by);
        Err(HostLifecycleError::Unsupported {
            op: LifecycleOp::Stop,
            reason: self.reason.clone(),
        })
    }

    async fn set_shutdown(
        &self,
        at_unix_ms: u64,
    ) -> Result<HostLifecycleState, HostLifecycleError> {
        let _ = at_unix_ms;
        Err(HostLifecycleError::Unsupported {
            op: LifecycleOp::SetShutdown,
            reason: self.reason.clone(),
        })
    }

    async fn extend_shutdown(&self, by_ms: u64) -> Result<HostLifecycleState, HostLifecycleError> {
        let _ = by_ms;
        Err(HostLifecycleError::Unsupported {
            op: LifecycleOp::ExtendShutdown,
            reason: self.reason.clone(),
        })
    }

    async fn cancel_shutdown(&self) -> Result<HostLifecycleState, HostLifecycleError> {
        Err(HostLifecycleError::Unsupported {
            op: LifecycleOp::CancelShutdown,
            reason: self.reason.clone(),
        })
    }
}
