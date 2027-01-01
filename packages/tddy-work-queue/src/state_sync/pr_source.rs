//! An item's pull request, kept on the item (`#queue-truth` 7/12): assigning a PR starts its sync,
//! each inbox event for it re-reads the PR and writes what changed through the door, and
//! unassigning stops the sync and clears its signals. A merged PR also sets the item's
//! `pr_status` merged, which readiness already counts as a met need.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;

use crate::api::state_sync::{PrSnapshots, QueueStateSync, SessionItemRef, StateSyncError};

/// The source PR state is written as.
pub const PR_STATE_SOURCE: &str = "github-pr";

/// One queue host's PR sync: which item carries which PR.
pub struct QueuePrSync {
    queues: SessionWorkQueues,
    door: Arc<dyn QueueStateSync>,
    snapshots: Arc<dyn PrSnapshots>,
    assigned: Mutex<BTreeMap<(String, u64), SessionItemRef>>,
}

impl QueuePrSync {
    pub fn new(
        queues: SessionWorkQueues,
        door: Arc<dyn QueueStateSync>,
        snapshots: Arc<dyn PrSnapshots>,
    ) -> Self {
        Self {
            queues,
            door,
            snapshots,
            assigned: Mutex::new(BTreeMap::new()),
        }
    }

    /// `item` now carries PR `number` of `repo`: read it and write its state.
    pub async fn assigned(
        &self,
        item: SessionItemRef,
        repo: &str,
        number: u64,
    ) -> Result<(), StateSyncError> {
        // TODO(pr-state): implement
        let _ = (&self.queues, &self.door, &self.snapshots, &self.assigned);
        let _ = (item, repo, number);
        Ok(())
    }

    /// `item` no longer carries a PR: stop its sync and clear its `pr.*` signals.
    pub async fn unassigned(&self, item: &SessionItemRef) -> Result<(), StateSyncError> {
        // TODO(pr-state): implement
        let _ = item;
        Ok(())
    }

    /// The inbox says PR `number` of `repo` changed; a PR no item carries is ignored.
    pub async fn on_pr_changed(&self, repo: &str, number: u64) -> Result<(), StateSyncError> {
        // TODO(pr-state): implement
        let _ = (repo, number);
        Ok(())
    }

    /// The repositories the queue must hear from — one inbox subscription each.
    pub fn repositories(&self) -> Vec<String> {
        // TODO(pr-state): implement
        Vec::new()
    }
}
