//! The queue's pull-request sync on this daemon (`#queue-truth` 7/12): each PR assigned to a work
//! item of a queue held here has its state kept on the item, through the queue's own door.
//!
//! The queue keeps **one inbox subscription per repository it has an assigned PR on**: an
//! assignment edit starts it (before the PR's first read, so no event falls between), and the last
//! assigned PR's unassignment drops it. Each subscription is read by its own task, which forwards
//! every event the inbox delivers as it arrives; a consumer reacts to it at once, handling what
//! piled up meanwhile as one burst. Nothing here polls GitHub — the inbox's own feed is what says
//! a PR changed, and the sync re-reads only that PR's rows, ETag-revalidated.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tddy_changeset_api::api::changeset::WorkQueue;
use tddy_github_inbox_api::api::{EventKind, GithubInboxReads, InboxEvent, RepoSlug, RowKey};
use tddy_work_queue::api::state_sync::{
    HoldsRefresh, PrSnapshots, QueuePrAssignments, QueuePrSyncs,
};
use tddy_work_queue::state_sync::QueuePrSync;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::queue_sync::QueueSyncHost;

pub(super) struct QueuePrHost {
    shared: Arc<Shared>,
    /// The events the readers forward; taken by one consumer at a time.
    events: tokio::sync::Mutex<mpsc::UnboundedReceiver<InboxEvent>>,
}

/// What every user's sync and the consumer share.
struct Shared {
    doors: Arc<QueueSyncHost>,
    inbox: Arc<dyn GithubInboxReads>,
    snapshots: Arc<dyn PrSnapshots>,
    /// One sync per OS user whose queues have had a PR assigned, built the first time it is asked
    /// for and kept.
    syncs: Mutex<HashMap<String, Arc<QueuePrSync>>>,
    /// The task reading each repository's subscription; ending it drops the subscription.
    readers: Mutex<HashMap<RepoSlug, JoinHandle<()>>>,
    forward: mpsc::UnboundedSender<InboxEvent>,
}

impl QueuePrHost {
    pub(super) fn new(
        doors: Arc<QueueSyncHost>,
        inbox: Arc<dyn GithubInboxReads>,
        snapshots: Arc<dyn PrSnapshots>,
    ) -> Arc<Self> {
        let (forward, events) = mpsc::unbounded_channel();
        Arc::new(Self {
            shared: Arc::new(Shared {
                doors,
                inbox,
                snapshots,
                syncs: Mutex::new(HashMap::new()),
                readers: Mutex::new(HashMap::new()),
                forward,
            }),
            events: tokio::sync::Mutex::new(events),
        })
    }

    /// React to the inbox's events for the life of the daemon; the task's handle is not kept.
    pub(super) fn spawn(self: &Arc<Self>) {
        let host = Arc::clone(self);
        tokio::spawn(async move { while host.handle_next_burst().await {} });
    }

    /// Wait for the next event, take every one that arrived with it, and tell each sync which PRs
    /// changed. `false` once no event can arrive any more.
    async fn handle_next_burst(&self) -> bool {
        let mut events = self.events.lock().await;
        let Some(first) = events.recv().await else {
            return false;
        };
        let mut burst = vec![first];
        while let Ok(more) = events.try_recv() {
            burst.push(more);
        }
        drop(events);
        self.shared.on_events(burst).await;
        true
    }
}

impl Shared {
    fn sync_for(&self, os_user: &str) -> Option<Arc<QueuePrSync>> {
        let mut syncs = self.syncs.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(sync) = syncs.get(os_user) {
            return Some(Arc::clone(sync));
        }
        let (queues, door) = self.doors.local_queue_door(os_user)?;
        // A PR change re-evaluates the queue's holds: running checks fill the CI slots.
        let holds: Arc<dyn HoldsRefresh> = Arc::clone(&self.doors) as _;
        let sync = Arc::new(
            QueuePrSync::new(queues, door, Arc::clone(&self.snapshots))
                .with_holds_refresh(holds, os_user),
        );
        syncs.insert(os_user.to_string(), Arc::clone(&sync));
        Some(sync)
    }

    fn syncs(&self) -> Vec<Arc<QueuePrSync>> {
        let syncs = self.syncs.lock().unwrap_or_else(|e| e.into_inner());
        syncs.values().cloned().collect()
    }

    /// The repositories some user's sync has an assigned PR on.
    fn wanted(&self) -> Vec<RepoSlug> {
        let mut wanted = Vec::new();
        for repo in self.syncs().iter().flat_map(|sync| sync.repositories()) {
            if let Some(slug) = slug_of(&repo) {
                if !wanted.contains(&slug) {
                    wanted.push(slug);
                }
            }
        }
        wanted
    }

    /// Hold one subscription per repository of `wanted`, and none else.
    fn follow(&self, wanted: &[RepoSlug]) {
        let mut readers = self.readers.lock().unwrap_or_else(|e| e.into_inner());
        readers.retain(|repo, reader| {
            let keep = wanted.contains(repo);
            if !keep {
                reader.abort();
            }
            keep
        });
        for repo in wanted {
            if readers.contains_key(repo) {
                continue;
            }
            let mut subscription = self.inbox.subscribe(
                repo,
                &[EventKind::Pr, EventKind::Checks, EventKind::Comments],
            );
            let forward = self.forward.clone();
            readers.insert(
                repo.clone(),
                tokio::spawn(async move {
                    while let Some(event) = subscription.next().await {
                        if forward.send(event).is_err() {
                            break;
                        }
                    }
                }),
            );
        }
    }

    /// Tell every sync of each PR `events` name; a PR no sync carries is ignored by it.
    async fn on_events(&self, events: Vec<InboxEvent>) {
        let syncs = self.syncs();
        let mut changed: Vec<(RepoSlug, u64)> = Vec::new();
        for event in &events {
            let watched: Vec<(u64, String)> = syncs
                .iter()
                .flat_map(|sync| sync.watched_prs(&repo_name(&event.repo)))
                .collect();
            let number = pr_named_by(event, &watched, |branch| {
                self.inbox
                    .peek_pr_for_head(&event.repo, branch)
                    .and_then(|cached| cached.value)
                    .map(|pr| pr.number)
            });
            if let Some(number) = number {
                if !changed.contains(&(event.repo.clone(), number)) {
                    changed.push((event.repo.clone(), number));
                }
            }
        }
        // The checks at a commit the queues keep as their trunk's tip settling is the trunk's own
        // news (`#queue-truth` 12/12).
        for event in &events {
            if let RowKey::ChecksAt { sha } = &event.row {
                self.doors.on_checks_at(sha).await;
            }
        }
        for (repo, number) in changed {
            for sync in &syncs {
                if let Err(error) = sync.on_pr_changed(&repo_name(&repo), number).await {
                    log::warn!(
                        "the queue's PR sync of {}#{number}: {error}",
                        repo_name(&repo)
                    );
                }
            }
        }
    }
}

/// One user's sync as the assignment hooks see it: each edit also brings the subscriptions along.
struct UserPrSync {
    shared: Arc<Shared>,
    sync: Arc<QueuePrSync>,
}

#[async_trait]
impl QueuePrAssignments for UserPrSync {
    async fn reconcile(&self, queue_owner_session_id: &str, queue: &WorkQueue) {
        // Subscribe to what the edit adds before its PRs are first read, so no event falls
        // between; drop what it leaves unassigned once it is done.
        let mut wanted = self.shared.wanted();
        for slug in QueuePrSync::repositories_in(queue)
            .iter()
            .filter_map(|repo| slug_of(repo))
        {
            if !wanted.contains(&slug) {
                wanted.push(slug);
            }
        }
        self.shared.follow(&wanted);
        QueuePrAssignments::reconcile(&*self.sync, queue_owner_session_id, queue).await;
        self.shared.follow(&self.shared.wanted());
    }
}

impl QueuePrSyncs for QueuePrHost {
    fn for_user(&self, os_user: &str) -> Option<Arc<dyn QueuePrAssignments>> {
        let sync = self.shared.sync_for(os_user)?;
        Some(Arc::new(UserPrSync {
            shared: Arc::clone(&self.shared),
            sync,
        }))
    }
}

/// The PR of `watched` (number and last-read head) an inbox `event` concerns, or `None` when it
/// concerns none: a PR or conversation row names its PR; a checks row names a head, matched
/// against the heads last read; a PR-for-head row is answered by `pr_of_branch` from the inbox's
/// cache, never with a request.
fn pr_named_by(
    event: &InboxEvent,
    watched: &[(u64, String)],
    pr_of_branch: impl Fn(&str) -> Option<u64>,
) -> Option<u64> {
    let is_watched = |number: u64| watched.iter().any(|(watched, _)| *watched == number);
    match &event.row {
        RowKey::Pr { number } | RowKey::Conversation { number } => {
            is_watched(*number).then_some(*number)
        }
        RowKey::PrForHead { branch } => pr_of_branch(branch).filter(|number| is_watched(*number)),
        RowKey::ChecksAt { sha } => watched
            .iter()
            .find(|(_, head)| head == sha)
            .map(|(number, _)| *number),
        RowKey::PrCommits { .. } | RowKey::BranchCommits { .. } | RowKey::Stack { .. } => None,
    }
}

fn repo_name(repo: &RepoSlug) -> String {
    format!("{}/{}", repo.owner, repo.name)
}

fn slug_of(repo: &str) -> Option<RepoSlug> {
    let (owner, name) = repo.split_once('/')?;
    Some(RepoSlug {
        owner: owner.to_string(),
        name: name.to_string(),
    })
}

#[cfg(test)]
mod tests;
