//! Readiness holds written onto the queue (`#queue-truth` 6/12): on each event that can change a
//! hold — a check starting or finishing, a session's lifecycle, a roster poll — the daemon refreshes
//! the queue, and each item's `limits.*` signals are set or cleared through the door.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_work_queue_rules::item_signals::SessionLifecycle;

use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_work_queue_rules::pr_changes::items_with_running_checks;
use tddy_work_queue_rules::readiness_holds::{evaluate_readiness, hold_signals, ItemReadiness};

use crate::api::state_sync::{
    HoldFactsSource, HoldsRefresh, QueueStateSync, SessionItemRef, SessionItemResolver,
    SessionLifecycleRecorder, StateSyncError,
};

/// The source holds are written as.
pub const READINESS_HOLDS_SOURCE: &str = "readiness-holds";

pub struct ReadinessHoldsSync {
    queues: SessionWorkQueues,
    door: Arc<dyn QueueStateSync>,
    facts: Arc<dyn HoldFactsSource>,
    clock: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl ReadinessHoldsSync {
    pub fn new(
        queues: SessionWorkQueues,
        door: Arc<dyn QueueStateSync>,
        facts: Arc<dyn HoldFactsSource>,
        clock: Arc<dyn Fn() -> u64 + Send + Sync>,
    ) -> Self {
        Self {
            queues,
            door,
            facts,
            clock,
        }
    }

    /// Evaluate the queue of `queue_owner_session_id` and write each item's holds; an item whose
    /// holds did not change writes nothing.
    pub async fn refresh(&self, queue_owner_session_id: &str) -> Result<(), StateSyncError> {
        let record = self
            .queues
            .read(queue_owner_session_id)
            .map_err(|error| StateSyncError::Store(error.to_string()))?
            .ok_or_else(|| StateSyncError::NoQueue {
                queue_owner_session_id: queue_owner_session_id.to_string(),
            })?;
        let mut facts = self
            .facts
            .facts(queue_owner_session_id)
            .await
            .map_err(|reason| StateSyncError::Store(format!("hold facts: {reason}")))?;
        // The queue's own items know whose PR has checks running (`#queue-truth` 7/12 writes it).
        facts
            .items_with_running_checks
            .extend(items_with_running_checks(&record.queue));
        let readiness = evaluate_readiness(&record.queue, &facts, (self.clock)());
        for (item_id, readiness) in readiness {
            let holds = match readiness {
                ItemReadiness::Held(holds) => holds,
                ItemReadiness::NeedsUnmet(_) | ItemReadiness::Ready => Vec::new(),
            };
            let item = SessionItemRef {
                queue_owner_session_id: queue_owner_session_id.to_string(),
                item_id,
            };
            self.door
                .apply(&item, &hold_signals(&holds), READINESS_HOLDS_SOURCE)
                .await?;
        }
        Ok(())
    }
}

/// A lifecycle recorder that, once it has recorded a session's lifecycle, re-evaluates the holds of
/// the queue the session's item is in: a running session fills a lane, an ended one frees it.
pub struct HoldsRefreshedAfterLifecycle {
    inner: Arc<dyn SessionLifecycleRecorder>,
    items: Arc<dyn SessionItemResolver>,
    holds: Arc<dyn HoldsRefresh>,
    os_user: String,
}

impl HoldsRefreshedAfterLifecycle {
    pub fn new(
        inner: Arc<dyn SessionLifecycleRecorder>,
        items: Arc<dyn SessionItemResolver>,
        holds: Arc<dyn HoldsRefresh>,
        os_user: &str,
    ) -> Self {
        Self {
            inner,
            items,
            holds,
            os_user: os_user.to_string(),
        }
    }
}

#[async_trait]
impl SessionLifecycleRecorder for HoldsRefreshedAfterLifecycle {
    async fn on_lifecycle(
        &self,
        session_id: &str,
        lifecycle: &SessionLifecycle,
    ) -> Result<(), StateSyncError> {
        let recorded = self.inner.on_lifecycle(session_id, lifecycle).await;
        if let Some(item) = self.items.item_of(session_id) {
            self.holds
                .refresh_holds(&self.os_user, &item.queue_owner_session_id)
                .await;
        }
        recorded
    }
}
