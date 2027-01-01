//! The first source of item state: the lifecycle of the item's own session.

use std::sync::Arc;

use tddy_work_queue_rules::item_signals::SessionLifecycle;

use crate::api::state_sync::{QueueStateSync, SessionItemResolver, StateSyncError};

/// Records a session's lifecycle on the work item it works on, under `session.lifecycle`, through
/// the door. A session of no item changes nothing.
pub struct QueueLifecycleSync {
    door: Arc<dyn QueueStateSync>,
    items: Arc<dyn SessionItemResolver>,
}

impl QueueLifecycleSync {
    pub fn new(door: Arc<dyn QueueStateSync>, items: Arc<dyn SessionItemResolver>) -> Self {
        Self { door, items }
    }

    /// Record `lifecycle` for `session_id`'s item, as the `session-lifecycle` source.
    pub async fn on_lifecycle(
        &self,
        session_id: &str,
        lifecycle: &SessionLifecycle,
    ) -> Result<(), StateSyncError> {
        // TODO(state-sync): implement
        let _ = (&self.door, &self.items, session_id, lifecycle);
        Ok(())
    }
}
