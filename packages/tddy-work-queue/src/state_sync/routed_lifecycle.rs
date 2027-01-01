//! The first source of item state, for a queue wherever it is held (`#queue-truth` 4/12): a
//! session's lifecycle, written through the routing door.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_work_queue_rules::item_signals::{
    lifecycle_signal, SessionLifecycle, SESSION_LIFECYCLE_SOURCE,
};

use super::route::RoutedStateSync;
use crate::api::state_sync::{RoutedItemResolver, SessionLifecycleRecorder, StateSyncError};

/// [`QueueLifecycleSync`](super::QueueLifecycleSync) over the routing door: a session whose item is
/// in a queue on another daemon is recorded there by the outbox and the direct call, the way one
/// whose queue is here is recorded through the local door.
pub struct RoutedLifecycleSync {
    door: Arc<RoutedStateSync>,
    items: Arc<dyn RoutedItemResolver>,
}

impl RoutedLifecycleSync {
    pub fn new(door: Arc<RoutedStateSync>, items: Arc<dyn RoutedItemResolver>) -> Self {
        Self { door, items }
    }
}

#[async_trait]
impl SessionLifecycleRecorder for RoutedLifecycleSync {
    async fn on_lifecycle(
        &self,
        session_id: &str,
        lifecycle: &SessionLifecycle,
    ) -> Result<(), StateSyncError> {
        let Some(item) = self.items.routed_item_of(session_id) else {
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
