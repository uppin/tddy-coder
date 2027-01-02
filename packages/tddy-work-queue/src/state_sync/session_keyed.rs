//! An item named by the session that works it (`#queue-truth` 4/12), found in the queue that holds
//! it — what the queue's host does with a write from a session on another host.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_changeset_api::api::changeset::QueueChange;
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_work_queue_rules::item_signals::SignalWrite;
use tddy_work_queue_rules::sync_wire::session_of_item_id;

use crate::api::state_sync::{QueueStateSync, SessionItemRef, StateSyncError};

/// A door that resolves an item named `session:<id>` to the node of the queue whose `session_id`
/// that is, and passes every write on to `inner`. An item named by its id passes unchanged.
pub struct SessionKeyedDoor {
    queues: SessionWorkQueues,
    inner: Arc<dyn QueueStateSync>,
}

impl SessionKeyedDoor {
    pub fn new(queues: SessionWorkQueues, inner: Arc<dyn QueueStateSync>) -> Self {
        Self { queues, inner }
    }

    /// The item id in the queue of `owner` that session `session_id` works.
    fn item_of_session(&self, owner: &str, session_id: &str) -> Result<String, StateSyncError> {
        let record = self
            .queues
            .read(owner)
            .map_err(|e| StateSyncError::Store(e.to_string()))?
            .ok_or_else(|| StateSyncError::NoQueue {
                queue_owner_session_id: owner.to_string(),
            })?;
        record
            .queue
            .nodes
            .into_iter()
            .find(|item| item.session_id.as_deref() == Some(session_id))
            .map(|item| item.node_id)
            .ok_or_else(|| {
                StateSyncError::Refused(format!(
                    "no item of the queue of session {owner} is worked by session {session_id}"
                ))
            })
    }
}

#[async_trait]
impl QueueStateSync for SessionKeyedDoor {
    async fn apply(
        &self,
        item: &SessionItemRef,
        writes: &[SignalWrite],
        source: &str,
    ) -> Result<Vec<QueueChange>, StateSyncError> {
        let Some(session_id) = session_of_item_id(&item.item_id) else {
            return self.inner.apply(item, writes, source).await;
        };
        let resolved = SessionItemRef {
            queue_owner_session_id: item.queue_owner_session_id.clone(),
            item_id: self.item_of_session(&item.queue_owner_session_id, session_id)?,
        };
        self.inner.apply(&resolved, writes, source).await
    }
}
