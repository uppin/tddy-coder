//! The automations a host keeps and the engine that runs them, as the daemon reaches them.

use std::sync::Arc;

use async_trait::async_trait;

use crate::api::error::AutomationError;
use crate::api::model::{Automation, AutomationPatch, NewAutomation, ProjectScope};
use crate::api::ports::{AutomationPorts, SessionEvent};

/// The automations kept on this host, as the tools, the operator's listing and the runner reach
/// them.
pub trait HostAutomations: Send + Sync {
    /// The automations clock: what a new or changed trigger is anchored to.
    fn now_unix_ms(&self) -> u64;

    /// Create an automation in `scope`, validated and with its first run computed.
    fn create(
        &self,
        scope: &ProjectScope,
        new: NewAutomation,
        now_unix_ms: u64,
    ) -> Result<Automation, AutomationError>;

    /// `scope`'s automations, oldest first.
    fn list(&self, scope: &ProjectScope) -> Vec<Automation>;

    /// Apply `patch`. A changed trigger is re-anchored at `now_unix_ms`.
    fn update(
        &self,
        scope: &ProjectScope,
        automation_id: &str,
        patch: AutomationPatch,
        now_unix_ms: u64,
    ) -> Result<Automation, AutomationError>;

    /// Delete one of `scope`'s automations.
    fn delete(&self, scope: &ProjectScope, automation_id: &str) -> Result<(), AutomationError>;

    /// The engine that runs these automations, delivering through `ports`.
    fn engine(self: Arc<Self>, ports: Arc<dyn AutomationPorts>) -> Arc<dyn AutomationRuns>;
}

/// The engine over one host's automations.
#[async_trait]
pub trait AutomationRuns: Send + Sync {
    /// Run everything due at `now_unix_ms`.
    async fn tick(&self, now_unix_ms: u64);

    /// React to one project-log record.
    async fn on_session_event(&self, event: &SessionEvent, now_unix_ms: u64);
}
