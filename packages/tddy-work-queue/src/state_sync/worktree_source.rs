//! An item's worktree on the item (`#queue-truth` 10/12): on its session's end, on a push of its
//! branch and on a slow timer, the daemon refreshes the item's worktree — path, size, cleanup state —
//! and the `worktree.state` signal through the door. Unchanged facts write nothing — not even a new
//! `measured_at_unix_ms`.

use std::sync::Arc;

use tddy_changeset_api::api::changeset::ItemWorktree;
use tddy_changeset_api::api::session_work_queue::{SessionWorkQueueError, SessionWorkQueues};
use tddy_work_queue_rules::worktree_state::{cleanup_state, worktree_signal};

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

    /// Re-read the worktree of `session_id` and record it on `item`: the worktree itself, then its
    /// `worktree.state` signal. A session with no worktree on record changes nothing.
    pub async fn refresh(
        &self,
        item: &SessionItemRef,
        session_id: &str,
    ) -> Result<(), StateSyncError> {
        let facts = self
            .facts
            .worktree_of(session_id)
            .await
            .map_err(|reason| StateSyncError::Store(format!("read worktree: {reason}")))?;
        let Some(facts) = facts else {
            return Ok(());
        };
        let worktree = ItemWorktree {
            host: facts.host,
            path: facts.path,
            size_bytes: facts.size_bytes,
            measured_at_unix_ms: (self.clock)(),
            cleanup: cleanup_state(&facts.seen),
        };
        self.record(item, &worktree)?;
        self.door
            .apply(item, &[worktree_signal(&worktree)], WORKTREE_SOURCE)
            .await?;
        Ok(())
    }

    /// Set the item's worktree — unless it already stands so, which writes nothing: the measurement
    /// time moves only with the facts.
    fn record(&self, item: &SessionItemRef, seen: &ItemWorktree) -> Result<(), StateSyncError> {
        let owner = item.queue_owner_session_id.as_str();
        self.queues
            .update(owner, |queue| {
                let Some(node) = queue.nodes.iter_mut().find(|n| n.node_id == item.item_id) else {
                    return;
                };
                let unchanged = node.worktree.as_ref().is_some_and(|held| {
                    ItemWorktree {
                        measured_at_unix_ms: seen.measured_at_unix_ms,
                        ..held.clone()
                    } == *seen
                });
                if !unchanged {
                    node.worktree = Some(seen.clone());
                }
            })
            .map(|_| ())
            .map_err(|error| match error {
                SessionWorkQueueError::NoQueue { .. } => StateSyncError::NoQueue {
                    queue_owner_session_id: owner.to_string(),
                },
                other => StateSyncError::Store(other.to_string()),
            })
    }
}
