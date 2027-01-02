//! `#queue-truth` 7/12: an item's pull-request changes are item changes in the queue.
//!
//! The inbox is a scripted map of PR snapshots; the queue is a real door over an in-memory store.
//!
//! PRD: `docs/ft/coder/1-WIP/PRD-2027-01-01-queue-truth-pr-state.md`.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_changeset_api::api::changeset::{BadgeTone, ItemSignal, WorkItem};
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_fs_testing::mem_fs;
use tddy_work_queue::api::state_sync::{
    PrSnapshots, QueueActivity, QueueActivitySink, SessionItemRef,
};
use tddy_work_queue::state_sync::{QueuePrSync, StoreStateSync};
use tddy_work_queue_rules::pr_changes::{AssignedItemPr, PrChecks, PrSnapshot, PrState};

const OWNER: &str = "orchestrator";
const REPO: &str = "uppin/tddy-coder";
const ITEM: &str = "n7";
const PR: u64 = 1703;
const START: u64 = 1_798_800_000_000;

#[derive(Default)]
struct TheInbox(Mutex<BTreeMap<u64, PrSnapshot>>);

#[async_trait]
impl PrSnapshots for TheInbox {
    async fn snapshot(&self, repo: &str, number: u64) -> Result<PrSnapshot, String> {
        assert_eq!(repo, REPO);
        self.0
            .lock()
            .unwrap()
            .get(&number)
            .cloned()
            .ok_or_else(|| format!("no PR #{number}"))
    }
}

#[derive(Default)]
struct Activities(Mutex<Vec<QueueActivity>>);

#[async_trait]
impl QueueActivitySink for Activities {
    async fn announce(&self, activity: QueueActivity) {
        self.0.lock().unwrap().push(activity);
    }
}

struct AQueue {
    queues: SessionWorkQueues,
    inbox: Arc<TheInbox>,
    activities: Arc<Activities>,
    sync: QueuePrSync,
}

fn an_open_pr_with(checks: PrChecks) -> PrSnapshot {
    PrSnapshot {
        number: PR,
        state: PrState::Open,
        head_sha: "abc123".to_string(),
        checks,
        review: None,
        mergeable: Some(true),
    }
}

fn a_queue_with_an_item() -> AQueue {
    let fs = mem_fs();
    let queues = SessionWorkQueues::with_fs("/data/sessions", fs.clone());
    queues
        .create_for_session(OWNER, "project-1", START)
        .unwrap();
    queues
        .update(OWNER, |queue| {
            queue.nodes.push(WorkItem {
                node_id: ITEM.to_string(),
                ..Default::default()
            })
        })
        .unwrap();
    let now = Arc::new(AtomicU64::new(START));
    let clock: Arc<dyn Fn() -> u64 + Send + Sync> = Arc::new(move || now.load(Ordering::SeqCst));
    let activities = Arc::new(Activities::default());
    let inbox = Arc::new(TheInbox::default());
    let sync = QueuePrSync::new(
        SessionWorkQueues::with_fs("/data/sessions", fs.clone()),
        Arc::new(StoreStateSync::new(
            SessionWorkQueues::with_fs("/data/sessions", fs),
            activities.clone(),
            clock,
        )),
        inbox.clone(),
    );
    AQueue {
        queues,
        inbox,
        activities,
        sync,
    }
}

fn the_item() -> SessionItemRef {
    SessionItemRef {
        queue_owner_session_id: OWNER.to_string(),
        item_id: ITEM.to_string(),
    }
}

impl AQueue {
    fn github_reports(&self, snapshot: PrSnapshot) {
        self.inbox
            .0
            .lock()
            .unwrap()
            .insert(snapshot.number, snapshot);
    }

    async fn the_pr_is_assigned(&self) {
        self.sync.assigned(the_item(), REPO, PR).await.unwrap();
    }

    async fn the_inbox_says_the_pr_changed(&self) {
        self.sync.on_pr_changed(REPO, PR).await.unwrap();
    }

    fn item(&self) -> WorkItem {
        self.queues
            .read(OWNER)
            .unwrap()
            .unwrap()
            .queue
            .nodes
            .into_iter()
            .find(|i| i.node_id == ITEM)
            .unwrap()
    }

    fn signal(&self, key: &str) -> Option<ItemSignal> {
        self.item().signals.into_iter().find(|s| s.key == key)
    }

    fn activities(&self) -> Vec<QueueActivity> {
        self.activities.0.lock().unwrap().clone()
    }
}

#[tokio::test]
async fn failing_checks_on_an_items_pr_are_an_item_change() {
    // Given — the assigned PR's checks are running
    let queue = a_queue_with_an_item();
    queue.github_reports(an_open_pr_with(PrChecks::Running));
    queue.the_pr_is_assigned().await;
    let before = queue.activities().len();

    // When — two checks fail
    queue.github_reports(an_open_pr_with(PrChecks::Failed {
        names: vec!["lint".to_string(), "test".to_string()],
    }));
    queue.the_inbox_says_the_pr_changed().await;

    // Then — the item shows it, and the owner is told once, naming the checks
    let checks = queue
        .signal("pr.checks")
        .expect("the checks show on the item");
    assert_eq!(checks.tone, BadgeTone::Danger);
    assert!(
        checks.text.contains("lint") && checks.text.contains("test"),
        "{}",
        checks.text
    );
    let new = &queue.activities()[before..];
    assert_eq!(new.len(), 1);
    assert!(new[0].wakes_the_owner);
    assert!(new[0].text.contains("lint"), "{}", new[0].text);
}

#[tokio::test]
async fn a_merged_pr_marks_its_item_merged() {
    // Given
    let queue = a_queue_with_an_item();
    queue.github_reports(an_open_pr_with(PrChecks::Passed));
    queue.the_pr_is_assigned().await;

    // When
    queue.github_reports(PrSnapshot {
        state: PrState::Merged,
        ..an_open_pr_with(PrChecks::Passed)
    });
    queue.the_inbox_says_the_pr_changed().await;

    // Then
    assert_eq!(
        queue.item().pr_status.map(|s| s.phase).as_deref(),
        Some("merged")
    );
    assert_eq!(
        queue.signal("pr.state").map(|s| s.text).as_deref(),
        Some("merged")
    );
}

#[tokio::test]
async fn a_pr_read_again_unchanged_writes_nothing() {
    // Given
    let queue = a_queue_with_an_item();
    queue.github_reports(an_open_pr_with(PrChecks::Passed));
    queue.the_pr_is_assigned().await;
    let revision = queue.queues.read(OWNER).unwrap().unwrap().queue.revision;
    let announced = queue.activities().len();

    // When
    queue.the_inbox_says_the_pr_changed().await;

    // Then
    assert_eq!(
        queue.queues.read(OWNER).unwrap().unwrap().queue.revision,
        revision
    );
    assert_eq!(queue.activities().len(), announced);
    assert!(announced >= 1, "the first read wrote the PR's state");
}

#[tokio::test]
async fn unassigning_a_pr_stops_its_sync_and_clears_its_signals() {
    // Given
    let queue = a_queue_with_an_item();
    queue.github_reports(an_open_pr_with(PrChecks::Running));
    queue.the_pr_is_assigned().await;
    assert_eq!(queue.sync.repositories(), vec![REPO.to_string()]);

    // When
    queue.sync.unassigned(&the_item()).await.unwrap();
    queue.github_reports(an_open_pr_with(PrChecks::Failed {
        names: vec!["lint".to_string()],
    }));
    queue.the_inbox_says_the_pr_changed().await;

    // Then
    assert!(
        queue
            .item()
            .signals
            .iter()
            .all(|s| !s.key.starts_with("pr.")),
        "{:?}",
        queue.item().signals
    );
    assert_eq!(queue.sync.repositories(), Vec::<String>::new());
}

fn item_carrying(number: u64) -> AssignedItemPr {
    AssignedItemPr {
        item_id: ITEM.to_string(),
        repo: REPO.to_string(),
        number,
    }
}

#[tokio::test]
async fn an_assignment_edit_starts_the_sync_of_the_pr_an_item_now_carries() {
    // Given — the queue's item carries no PR yet
    let queue = a_queue_with_an_item();
    queue.github_reports(an_open_pr_with(PrChecks::Failed {
        names: vec!["lint".to_string()],
    }));

    // When — the edit says the item carries the PR
    queue.sync.reconcile(OWNER, &[item_carrying(PR)]).await;

    // Then — its state shows on the item and the queue listens to its repository
    assert_eq!(
        queue.signal("pr.checks").map(|s| s.tone),
        Some(BadgeTone::Danger)
    );
    assert_eq!(queue.sync.repositories(), vec![REPO.to_string()]);
}

#[tokio::test]
async fn an_assignment_edit_that_drops_the_pr_stops_its_sync_and_clears_its_signals() {
    // Given
    let queue = a_queue_with_an_item();
    queue.github_reports(an_open_pr_with(PrChecks::Passed));
    queue.sync.reconcile(OWNER, &[item_carrying(PR)]).await;

    // When
    queue.sync.reconcile(OWNER, &[]).await;

    // Then
    assert!(queue
        .item()
        .signals
        .iter()
        .all(|s| !s.key.starts_with("pr.")));
    assert_eq!(queue.sync.repositories(), Vec::<String>::new());
}

#[tokio::test]
async fn an_edit_that_leaves_the_assignment_as_it_was_writes_nothing() {
    // Given
    let queue = a_queue_with_an_item();
    queue.github_reports(an_open_pr_with(PrChecks::Passed));
    queue.sync.reconcile(OWNER, &[item_carrying(PR)]).await;
    let revision = queue.queues.read(OWNER).unwrap().unwrap().queue.revision;

    // When
    queue.sync.reconcile(OWNER, &[item_carrying(PR)]).await;

    // Then
    assert_eq!(
        queue.queues.read(OWNER).unwrap().unwrap().queue.revision,
        revision
    );
}

#[tokio::test]
async fn an_item_re_pointed_at_another_pr_follows_the_new_one() {
    // Given — the item carries PR 1703
    let queue = a_queue_with_an_item();
    queue.github_reports(an_open_pr_with(PrChecks::Passed));
    queue.sync.reconcile(OWNER, &[item_carrying(PR)]).await;

    // When — it is re-pointed at PR 1800, which is merged
    queue.github_reports(PrSnapshot {
        number: 1800,
        state: PrState::Merged,
        ..an_open_pr_with(PrChecks::Passed)
    });
    queue.sync.reconcile(OWNER, &[item_carrying(1800)]).await;

    // Then — only the new PR is followed
    assert_eq!(
        queue.sync.watched_prs(REPO),
        vec![(1800, "abc123".to_string())]
    );
    assert_eq!(
        queue.signal("pr.state").map(|s| s.text).as_deref(),
        Some("merged")
    );
}
