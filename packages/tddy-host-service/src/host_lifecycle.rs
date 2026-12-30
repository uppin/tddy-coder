//! Which provider a host id's lifecycle comes from: [`HostLifecycles`] resolves an id to its kind's
//! provider; a daemon host and an SSH host get [`NoLifecycle`]. The port itself, its values and the
//! id grammar are the interface's ([`tddy_host_service_api::api::host_lifecycle`]).
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-coder-lifecycle.md

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use tddy_task_api::api::Tasks;

pub use tddy_host_service_api::api::host_lifecycle::*;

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
        tasks: &dyn Tasks,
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
        tasks: &dyn Tasks,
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
