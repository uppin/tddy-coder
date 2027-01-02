//! The routing door, for the one item a reconciler writes (`#queue-truth` 5/12).

use std::sync::Arc;

use async_trait::async_trait;
use tddy_changeset_api::api::changeset::QueueChange;
use tddy_work_queue_rules::item_signals::SignalWrite;

use super::route::RoutedStateSync;
use crate::api::state_sync::{QueueStateSync, RoutedItemRef, SessionItemRef, StateSyncError};

/// [`QueueStateSync`] over the routing door, for an item whose queue is held by the daemon
/// `queue_daemon_instance_id` — empty for this daemon. A queue held here is written through the
/// local door; one on another daemon is kept in the outbox and sent by the direct call, so a
/// reconciler names no transport.
pub struct RoutedItemDoor {
    door: Arc<RoutedStateSync>,
    queue_daemon_instance_id: String,
}

impl RoutedItemDoor {
    pub fn new(door: Arc<RoutedStateSync>, queue_daemon_instance_id: impl Into<String>) -> Self {
        Self {
            door,
            queue_daemon_instance_id: queue_daemon_instance_id.into(),
        }
    }
}

#[async_trait]
impl QueueStateSync for RoutedItemDoor {
    async fn apply(
        &self,
        item: &SessionItemRef,
        writes: &[SignalWrite],
        source: &str,
    ) -> Result<Vec<QueueChange>, StateSyncError> {
        let routed = RoutedItemRef {
            item: item.clone(),
            queue_daemon_instance_id: self.queue_daemon_instance_id.clone(),
        };
        self.door.apply(&routed, writes, source).await
    }
}
