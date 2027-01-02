//! An item's pull request, kept on the item (`#queue-truth` 7/12): assigning a PR starts its sync,
//! each inbox event for it re-reads the PR and writes what changed through the door, and
//! unassigning stops the sync and clears its signals. A merged PR also sets the item's
//! `pr_status` merged, which readiness already counts as a met need.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use tddy_changeset_api::api::changeset::{GithubPrStatus, WorkQueue};
use tddy_changeset_api::api::session_work_queue::{SessionWorkQueueError, SessionWorkQueues};
use tddy_work_queue_rules::pr_changes::{cleared_pr_signals, pr_signals, PrState};

use async_trait::async_trait;
use tddy_work_queue_rules::pr_changes::{assigned_prs, AssignedItemPr};

use crate::api::state_sync::{
    HoldsRefresh, PrSnapshots, QueuePrAssignments, QueueStateSync, SessionItemRef, StateSyncError,
};

/// The source PR state is written as.
pub const PR_STATE_SOURCE: &str = "github-pr";

/// One queue host's PR sync: which item carries which PR.
pub struct QueuePrSync {
    queues: SessionWorkQueues,
    door: Arc<dyn QueueStateSync>,
    snapshots: Arc<dyn PrSnapshots>,
    assigned: Mutex<BTreeMap<(String, u64), SessionItemRef>>,
    /// The head each assigned PR was last read at, which a checks event names it by.
    heads: Mutex<BTreeMap<(String, u64), String>>,
    /// Re-evaluates the queue's readiness holds after a PR change, as this OS user: a PR whose checks
    /// start or finish takes or frees a CI slot.
    holds: Option<(Arc<dyn HoldsRefresh>, String)>,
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
            heads: Mutex::new(BTreeMap::new()),
            holds: None,
        }
    }

    /// After each PR change written to an item, re-evaluate its queue's holds through `holds`, as
    /// `os_user`'s queue (`#queue-truth` 7/12: the CI-slot hold counts running checks).
    pub fn with_holds_refresh(mut self, holds: Arc<dyn HoldsRefresh>, os_user: &str) -> Self {
        self.holds = Some((holds, os_user.to_string()));
        self
    }

    /// `item` now carries PR `number` of `repo`: read it and write its state. The PR stays
    /// assigned when its first read fails, so the next inbox event for it retries.
    pub async fn assigned(
        &self,
        item: SessionItemRef,
        repo: &str,
        number: u64,
    ) -> Result<(), StateSyncError> {
        self.forget(&item);
        self.assigned
            .lock()
            .unwrap()
            .insert((repo.to_string(), number), item.clone());
        self.sync_item(&item, repo, number).await
    }

    /// `item` no longer carries a PR: stop its sync and clear its `pr.*` signals.
    pub async fn unassigned(&self, item: &SessionItemRef) -> Result<(), StateSyncError> {
        self.forget(item);
        let written = self
            .door
            .apply(item, &cleared_pr_signals(), PR_STATE_SOURCE)
            .await?;
        self.holds_after(item, !written.is_empty()).await;
        Ok(())
    }

    /// The inbox says PR `number` of `repo` changed; a PR no item carries is ignored.
    pub async fn on_pr_changed(&self, repo: &str, number: u64) -> Result<(), StateSyncError> {
        let carrier = self
            .assigned
            .lock()
            .unwrap()
            .get(&(repo.to_string(), number))
            .cloned();
        match carrier {
            Some(item) => self.sync_item(&item, repo, number).await,
            None => Ok(()),
        }
    }

    /// The repositories the queue must hear from — one inbox subscription each.
    pub fn repositories(&self) -> Vec<String> {
        let assigned = self.assigned.lock().unwrap();
        let mut repositories: Vec<String> = assigned.keys().map(|(repo, _)| repo.clone()).collect();
        repositories.dedup();
        repositories
    }

    /// Stop syncing whatever PR `item` carried, and forget the head it was read at.
    fn forget(&self, item: &SessionItemRef) {
        let mut assigned = self.assigned.lock().unwrap();
        assigned.retain(|_, carrier| carrier != item);
        self.heads
            .lock()
            .unwrap()
            .retain(|key, _| assigned.contains_key(key));
    }

    /// The repositories `queue`'s items carry PRs on — what an edit adds to the queue's inbox
    /// subscriptions before the PRs are first read.
    pub fn repositories_in(queue: &WorkQueue) -> Vec<String> {
        let mut repositories: Vec<String> = assigned_prs(queue)
            .into_iter()
            .map(|assigned| assigned.repo)
            .collect();
        repositories.sort();
        repositories.dedup();
        repositories
    }

    /// The assigned PRs of `repo` with the head each was last read at (empty before its first
    /// read) — what an inbox event is matched to a PR by.
    pub fn watched_prs(&self, repo: &str) -> Vec<(u64, String)> {
        let heads = self.heads.lock().unwrap();
        self.assigned
            .lock()
            .unwrap()
            .keys()
            .filter(|(assigned_repo, _)| assigned_repo == repo)
            .map(|key| (key.1, heads.get(key).cloned().unwrap_or_default()))
            .collect()
    }

    /// Make the sync of `queue_owner_session_id`'s queue match `assigned`: a PR an item did not
    /// carry is started, one it stopped carrying is stopped. A failure on one item is logged and
    /// leaves the others to their turn.
    pub async fn reconcile(&self, queue_owner_session_id: &str, assigned: &[AssignedItemPr]) {
        let item_of = |item_id: &str| SessionItemRef {
            queue_owner_session_id: queue_owner_session_id.to_string(),
            item_id: item_id.to_string(),
        };
        let carried: Vec<((String, u64), SessionItemRef)> = self
            .assigned
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, item)| item.queue_owner_session_id == queue_owner_session_id)
            .map(|(pr, item)| (pr.clone(), item.clone()))
            .collect();
        for ((repo, number), item) in &carried {
            let still = assigned.iter().any(|now| {
                now.item_id == item.item_id && now.repo == *repo && now.number == *number
            });
            let moved_on = assigned.iter().any(|now| now.item_id == item.item_id);
            if !still && !moved_on {
                if let Err(error) = self.unassigned(item).await {
                    log::warn!("the PR sync of {}: {error}", item.item_id);
                }
            }
        }
        for now in assigned {
            let already = carried.iter().any(|((repo, number), item)| {
                item.item_id == now.item_id && *repo == now.repo && *number == now.number
            });
            if !already {
                if let Err(error) = self
                    .assigned(item_of(&now.item_id), &now.repo, now.number)
                    .await
                {
                    log::warn!("the PR sync of {}: {error}", now.item_id);
                }
            }
        }
    }

    /// Read the PR and write what it shows on `item`: its `pr_status` when merged, then its signals.
    async fn sync_item(
        &self,
        item: &SessionItemRef,
        repo: &str,
        number: u64,
    ) -> Result<(), StateSyncError> {
        let snapshot = self
            .snapshots
            .snapshot(repo, number)
            .await
            .map_err(|reason| StateSyncError::Store(format!("read {repo}#{number}: {reason}")))?;
        self.heads
            .lock()
            .unwrap()
            .insert((repo.to_string(), number), snapshot.head_sha.clone());
        if snapshot.state == PrState::Merged {
            self.mark_merged(item)?;
        }
        let written = self
            .door
            .apply(item, &pr_signals(&snapshot), PR_STATE_SOURCE)
            .await?;
        self.holds_after(item, !written.is_empty()).await;
        Ok(())
    }

    /// A PR change was written to `item`: its queue's holds may have changed with it.
    async fn holds_after(&self, item: &SessionItemRef, changed: bool) {
        if let (true, Some((holds, os_user))) = (changed, &self.holds) {
            holds
                .refresh_holds(os_user, &item.queue_owner_session_id)
                .await;
        }
    }

    /// Record the item's PR as merged, which readiness counts as a met need.
    fn mark_merged(&self, item: &SessionItemRef) -> Result<(), StateSyncError> {
        let owner = item.queue_owner_session_id.as_str();
        self.queues
            .update(owner, |queue| set_merged(queue, &item.item_id))
            .map(|_| ())
            .map_err(|error| match error {
                SessionWorkQueueError::NoQueue { .. } => StateSyncError::NoQueue {
                    queue_owner_session_id: owner.to_string(),
                },
                other => StateSyncError::Store(other.to_string()),
            })
    }
}

#[async_trait]
impl QueuePrAssignments for QueuePrSync {
    async fn reconcile(&self, queue_owner_session_id: &str, queue: &WorkQueue) {
        QueuePrSync::reconcile(self, queue_owner_session_id, &assigned_prs(queue)).await;
    }
}

fn set_merged(queue: &mut WorkQueue, item_id: &str) {
    let Some(node) = queue.nodes.iter_mut().find(|node| node.node_id == item_id) else {
        return;
    };
    match node.pr_status.as_mut() {
        Some(status) => status.phase = "merged".to_string(),
        None => {
            node.pr_status = Some(GithubPrStatus {
                phase: "merged".to_string(),
                url: None,
                error: None,
            })
        }
    }
}
