//! An item's worktree on the item (`#queue-truth` 10/12): on its session's end, on a push of its
//! branch and on a slow timer, the daemon refreshes the item's worktree — path, size, cleanup state —
//! and the `worktree.state` signal through the door. Unchanged facts write nothing — not even a new
//! `measured_at_unix_ms`.

use std::sync::Arc;

use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;

use crate::api::state_sync::{QueueStateSync, SessionItemRef, StateSyncError, WorktreeFactsSource};

/// The source worktree state is written as.
pub const WORKTREE_SOURCE: &str = "worktree";

pub struct QueueWorktreeSync {
    queues: SessionWorkQueues,
    door: Arc<dyn QueueStateSync>,
    facts: Arc<dyn WorktreeFactsSource>,
    clock: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl QueueWorktreeSync {
    pub fn new(
        queues: SessionWorkQueues,
        door: Arc<dyn QueueStateSync>,
        facts: Arc<dyn WorktreeFactsSource>,
        clock: Arc<dyn Fn() -> u64 + Send + Sync>,
    ) -> Self {
        Self {
            queues,
            door,
            facts,
            clock,
        }
    }

    /// Re-read the worktree of `session_id` and record it on `item`.
    pub async fn refresh(
        &self,
        item: &SessionItemRef,
        session_id: &str,
    ) -> Result<(), StateSyncError> {
        // TODO(worktree-link): implement
        let _ = (&self.queues, &self.door, &self.facts, &self.clock);
        let _ = (item, session_id);
        Ok(())
    }
}
