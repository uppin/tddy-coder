//! `#queue-truth` 10/12: an item shows its worktree, its size on disk and whether it can be cleaned.
//!
//! The worktree service is a fake the test sets; the queue is a real door over an in-memory store.
//!
//! PRD: `docs/ft/coder/1-WIP/PRD-2027-01-01-queue-truth-worktree-link.md`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_changeset_api::api::changeset::{ItemWorktree, WorkItem, WorktreeCleanup};
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_fs_testing::mem_fs;
use tddy_work_queue::api::state_sync::{
    QueueActivity, QueueActivitySink, SessionItemRef, WorktreeFacts, WorktreeFactsSource,
};
use tddy_work_queue::state_sync::{QueueWorktreeSync, StoreStateSync};
use tddy_work_queue_rules::worktree_state::WorktreeObservation;

const OWNER: &str = "orchestrator";
const SESSION: &str = "worker";
const ITEM: &str = "n10";
const PATH: &str = "/Users/dev/Code/tddy-coder/.worktrees/worktree-link";
const START: u64 = 1_798_800_000_000;
const GIB: u64 = 1 << 30;

#[derive(Default)]
struct TheWorktreeService(Mutex<Option<WorktreeFacts>>);

#[async_trait]
impl WorktreeFactsSource for TheWorktreeService {
    async fn worktree_of(&self, session_id: &str) -> Result<Option<WorktreeFacts>, String> {
        assert_eq!(session_id, SESSION);
        Ok(self.0.lock().unwrap().clone())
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

struct AWorld {
    queues: SessionWorkQueues,
    service: Arc<TheWorktreeService>,
    activities: Arc<Activities>,
    now: Arc<AtomicU64>,
    sync: QueueWorktreeSync,
}

fn an_item_whose_session_has_a_worktree() -> AWorld {
    let fs = mem_fs();
    let queues = SessionWorkQueues::with_fs("/data/sessions", fs.clone());
    queues
        .create_for_session(OWNER, "project-1", START)
        .unwrap();
    queues
        .update(OWNER, |queue| {
            queue.nodes.push(WorkItem {
                node_id: ITEM.to_string(),
                session_id: Some(SESSION.to_string()),
                ..Default::default()
            })
        })
        .unwrap();
    let now = Arc::new(AtomicU64::new(START));
    let clock: Arc<dyn Fn() -> u64 + Send + Sync> = {
        let now = now.clone();
        Arc::new(move || now.load(Ordering::SeqCst))
    };
    let activities = Arc::new(Activities::default());
    let service = Arc::new(TheWorktreeService::default());
    let sync = QueueWorktreeSync::new(
        SessionWorkQueues::with_fs("/data/sessions", fs.clone()),
        Arc::new(StoreStateSync::new(
            SessionWorkQueues::with_fs("/data/sessions", fs),
            activities.clone(),
            clock.clone(),
        )),
        service.clone(),
        clock,
    );
    AWorld {
        queues,
        service,
        activities,
        now,
        sync,
    }
}

impl AWorld {
    fn the_service_sees(&self, size_gib: u64, seen: WorktreeObservation) {
        *self.service.0.lock().unwrap() = Some(WorktreeFacts {
            host: String::new(),
            path: PATH.to_string(),
            size_bytes: Some(size_gib * GIB),
            seen,
        });
    }

    async fn the_daemon_refreshes(&self) {
        self.sync
            .refresh(
                &SessionItemRef {
                    queue_owner_session_id: OWNER.to_string(),
                    item_id: ITEM.to_string(),
                },
                SESSION,
            )
            .await
            .unwrap();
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
}

fn clean_and_pushed() -> WorktreeObservation {
    WorktreeObservation {
        exists: true,
        session_running: false,
        dirty: false,
        unpushed_commits: 0,
    }
}

#[tokio::test]
async fn an_items_worktree_size_and_state_are_recorded_when_its_session_ends() {
    // Given
    let world = an_item_whose_session_has_a_worktree();
    world.the_service_sees(21, clean_and_pushed());

    // When
    world.the_daemon_refreshes().await;

    // Then
    assert_eq!(
        world.item().worktree,
        Some(ItemWorktree {
            host: String::new(),
            path: PATH.to_string(),
            size_bytes: Some(21 * GIB),
            measured_at_unix_ms: START,
            cleanup: WorktreeCleanup::CleanAndPushed,
        })
    );
    let state = world
        .item()
        .signals
        .into_iter()
        .find(|s| s.key == "worktree.state")
        .expect("the state shows on the item");
    assert!(state.text.contains("21 GiB"), "{}", state.text);
    assert_eq!(world.activities.0.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_removed_worktree_is_recorded_as_removed() {
    // Given
    let world = an_item_whose_session_has_a_worktree();
    world.the_service_sees(21, clean_and_pushed());
    world.the_daemon_refreshes().await;

    // When — it is gone
    world.the_service_sees(
        0,
        WorktreeObservation {
            exists: false,
            ..clean_and_pushed()
        },
    );
    world.the_daemon_refreshes().await;

    // Then
    assert_eq!(
        world.item().worktree.map(|w| w.cleanup),
        Some(WorktreeCleanup::Removed)
    );
}

#[tokio::test]
async fn unchanged_facts_write_nothing() {
    // Given
    let world = an_item_whose_session_has_a_worktree();
    world.the_service_sees(21, clean_and_pushed());
    world.the_daemon_refreshes().await;
    let before = world.queues.read(OWNER).unwrap().unwrap().queue;

    // When — the timer re-reads an hour later
    world.now.fetch_add(3_600_000, Ordering::SeqCst);
    world.the_daemon_refreshes().await;

    // Then
    assert_eq!(world.queues.read(OWNER).unwrap().unwrap().queue, before);
    assert_eq!(world.activities.0.lock().unwrap().len(), 1);
}
