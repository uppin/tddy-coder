//! The action-runtime port: what runs an [`ActionSpec`] as a task.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_task_api::api::{TaskHandle, Tasks};

use super::{ActionError, ActionSpec};

/// Runs an action as a task registered in `tasks`.
///
/// `tddy-actions`' `ProcessRuntime` is the implementation; wiring hands it to whatever runs
/// actions, and there is no default.
#[async_trait]
pub trait ActionRuntime: Send + Sync {
    /// Spawn `spec` in `tasks`, filed under `session_id`.
    async fn spawn(
        &self,
        tasks: &dyn Tasks,
        spec: ActionSpec,
        session_id: String,
    ) -> Result<Arc<TaskHandle>, ActionError>;
}
