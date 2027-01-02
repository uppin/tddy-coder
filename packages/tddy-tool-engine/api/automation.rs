//! What the four automation tools need from their host.

use async_trait::async_trait;
use serde_json::Value;
use tddy_automations_api::api::model::{AutomationPatch, NewAutomation};
use tddy_worktree_service_rules::session_target::HomeCaller;

use crate::api::project_home::ProjectHomePort;

/// The refusal of a port that keeps no automations.
pub const NO_AUTOMATIONS: &str = "this host keeps no automations";

/// What the tools need from the daemon: its automations store, scoped to the caller's project and
/// OS user, with the caller's role, the target and the limits checked there.
///
/// Every default refuses, so a port that keeps no automations need not name them.
#[async_trait]
pub trait AutomationToolPort: ProjectHomePort {
    /// Create `request` for `home`; answers the automation.
    async fn create_automation(
        &self,
        home: &HomeCaller,
        request: NewAutomation,
    ) -> Result<Value, String> {
        let _ = (home, request);
        Err(NO_AUTOMATIONS.to_string())
    }

    /// `home`'s project's automations; answers `{automations}`.
    async fn list_automations(&self, home: &HomeCaller) -> Result<Value, String> {
        let _ = home;
        Err(NO_AUTOMATIONS.to_string())
    }

    /// Apply `patch` to `automation_id`; answers the automation.
    async fn update_automation(
        &self,
        home: &HomeCaller,
        automation_id: &str,
        patch: AutomationPatch,
    ) -> Result<Value, String> {
        let _ = (home, automation_id, patch);
        Err(NO_AUTOMATIONS.to_string())
    }

    /// Delete `automation_id`; answers `{automation_id, deleted: true}`.
    async fn delete_automation(
        &self,
        home: &HomeCaller,
        automation_id: &str,
    ) -> Result<Value, String> {
        let _ = (home, automation_id);
        Err(NO_AUTOMATIONS.to_string())
    }
}
