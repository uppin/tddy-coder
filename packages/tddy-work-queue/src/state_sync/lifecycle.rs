//! The first source of item state: the lifecycle of the item's own session.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_work_queue_rules::item_signals::{
    lifecycle_signal, SessionLifecycle, SESSION_LIFECYCLE_SOURCE,
};

use crate::api::state_sync::{
    QueueStateSync, SessionItemResolver, SessionLifecycleRecorder, StateSyncError,
};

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
        let Some(item) = self.items.item_of(session_id) else {
            log::debug!(
                "session {session_id} works on no queue item; its lifecycle is not recorded"
            );
            return Ok(());
        };
        let write = lifecycle_signal(lifecycle);
        self.door
            .apply(
                &item,
                std::slice::from_ref(&write),
                SESSION_LIFECYCLE_SOURCE,
            )
            .await
            .map(|_| ())
    }
}

#[async_trait]
impl SessionLifecycleRecorder for QueueLifecycleSync {
    async fn on_lifecycle(
        &self,
        session_id: &str,
        lifecycle: &SessionLifecycle,
    ) -> Result<(), StateSyncError> {
        QueueLifecycleSync::on_lifecycle(self, session_id, lifecycle).await
    }
}
