//! `#queue-truth` 6/12: CI slots, lane caps, disk floors and host shutdown hold an item's readiness,
//! and each hold's arrival and release is a queue change the owner is told about.
//!
//! The queue is a real door over an in-memory store; the facts outside it (running checks, the host
//! roster) are a fake the test sets.
//!
//! PRD: `docs/ft/coder/1-WIP/PRD-2027-01-01-queue-truth-readiness-limits.md`.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_changeset_api::api::changeset::{ItemSignal, QueueLimits, WorkItem};
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_fs_testing::mem_fs;
use tddy_work_queue::api::state_sync::{
    HoldFactsSource, QueueActivity, QueueActivitySink, QueueStateSync, SessionItemRef,
};
use tddy_work_queue::state_sync::{ReadinessHoldsSync, StoreStateSync};
use tddy_work_queue_rules::item_signals::{lifecycle_signal, SessionLifecycle};
use tddy_work_queue_rules::readiness_holds::{HoldFacts, HostFacts};

const OWNER: &str = "orchestrator";
const START: u64 = 1_798_800_000_000;
const GIB: u64 = 1 << 30;

#[derive(Default)]
struct TheWorldOutside(Mutex<HoldFacts>);

#[async_trait]
impl HoldFactsSource for TheWorldOutside {
    async fn facts(&self, _owner: &str) -> Result<HoldFacts, String> {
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

struct AQueue {
    queues: SessionWorkQueues,
    outside: Arc<TheWorldOutside>,
    activities: Arc<Activities>,
    door: Arc<StoreStateSync>,
    holds: ReadinessHoldsSync,
}

fn a_queue_of(limits: QueueLimits, items: &[&str]) -> AQueue {
    let fs = mem_fs();
    let queues = SessionWorkQueues::with_fs("/data/sessions", fs.clone());
    queues
        .create_for_session(OWNER, "project-1", START)
        .unwrap();
    queues
        .update(OWNER, |queue| {
            queue.limits = Some(limits);
            for id in items {
                queue.nodes.push(WorkItem {
                    node_id: id.to_string(),
                    ..Default::default()
                });
            }
        })
        .unwrap();
    let now = Arc::new(AtomicU64::new(START));
    let clock: Arc<dyn Fn() -> u64 + Send + Sync> = Arc::new(move || now.load(Ordering::SeqCst));
    let activities = Arc::new(Activities::default());
    let door = Arc::new(StoreStateSync::new(
        SessionWorkQueues::with_fs("/data/sessions", fs.clone()),
        activities.clone(),
        clock.clone(),
    ));
    let outside = Arc::new(TheWorldOutside::default());
    let holds = ReadinessHoldsSync::new(
        SessionWorkQueues::with_fs("/data/sessions", fs),
        door.clone(),
        outside.clone(),
        clock,
    );
    AQueue {
        queues,
        outside,
        activities,
        door,
        holds,
    }
}

impl AQueue {
    fn checks_are_running_for(&self, items: &[&str]) {
        self.outside.0.lock().unwrap().items_with_running_checks =
            items.iter().map(|i| i.to_string()).collect::<BTreeSet<_>>();
    }

    fn items_start_on(&self, host: &str, facts: HostFacts, items: &[&str]) {
        let mut outside = self.outside.0.lock().unwrap();
        for item in items {
            outside
                .host_of_item
                .insert(item.to_string(), host.to_string());
        }
        outside.hosts.insert(host.to_string(), facts);
    }

    async fn the_session_of(&self, item: &str, lifecycle: SessionLifecycle) {
        self.door
            .apply(
                &SessionItemRef {
                    queue_owner_session_id: OWNER.to_string(),
                    item_id: item.to_string(),
                },
                &[lifecycle_signal(&lifecycle)],
                "session-lifecycle",
            )
            .await
            .unwrap();
    }

    async fn the_daemon_refreshes(&self) {
        self.holds.refresh(OWNER).await.unwrap();
    }

    fn held(&self, item: &str) -> Vec<String> {
        self.signals(item)
            .into_iter()
            .filter(|s| s.key.starts_with("limits."))
            .map(|s| s.text)
            .collect()
    }

    fn signals(&self, item: &str) -> Vec<ItemSignal> {
        self.queues
            .read(OWNER)
            .unwrap()
            .unwrap()
            .queue
            .nodes
            .into_iter()
            .find(|i| i.node_id == item)
            .map(|i| i.signals)
            .unwrap_or_default()
    }

    fn activity_count(&self) -> usize {
        self.activities.0.lock().unwrap().len()
    }
}

#[tokio::test]
async fn an_item_past_the_ci_slot_cap_is_held_with_the_reason() {
    // Given — cap 2, two items building
    let queue = a_queue_of(
        QueueLimits {
            ci_slots: Some(2),
            ..Default::default()
        },
        &["n1", "n2", "n3"],
    );
    queue.checks_are_running_for(&["n1", "n2"]);

    // When
    queue.the_daemon_refreshes().await;

    // Then
    assert_eq!(queue.held("n3"), vec!["held: CI slots 2/2".to_string()]);
    assert_eq!(queue.activity_count(), 1);
}

#[tokio::test]
async fn a_released_hold_makes_the_item_ready_and_is_announced() {
    // Given — n3 held on CI slots
    let queue = a_queue_of(
        QueueLimits {
            ci_slots: Some(2),
            ..Default::default()
        },
        &["n1", "n2", "n3"],
    );
    queue.checks_are_running_for(&["n1", "n2"]);
    queue.the_daemon_refreshes().await;

    // When — n1's checks finish
    queue.checks_are_running_for(&["n2"]);
    queue.the_daemon_refreshes().await;
    queue.the_daemon_refreshes().await;

    // Then — released once, and nothing more on the unchanged refresh
    assert_eq!(queue.held("n3"), Vec::<String>::new());
    assert_eq!(queue.activity_count(), 2);
}

#[tokio::test]
async fn a_host_below_the_disk_floor_holds_items_whose_session_runs_there() {
    // Given
    let queue = a_queue_of(
        QueueLimits {
            disk_floor_bytes: Some(15 * GIB),
            ..Default::default()
        },
        &["n1"],
    );
    queue.items_start_on(
        "this-mac",
        HostFacts {
            free_disk_bytes: Some(10 * GIB),
            shutdown_at_unix_ms: None,
        },
        &["n1"],
    );

    // When
    queue.the_daemon_refreshes().await;

    // Then
    assert_eq!(
        queue.held("n1"),
        vec!["held: this-mac has 10 GiB free, floor 15 GiB".to_string()]
    );
}

#[tokio::test]
async fn a_host_shutting_down_holds_new_starts_on_it() {
    // Given — the host shuts down in ten minutes
    let queue = a_queue_of(QueueLimits::default(), &["n1"]);
    queue.items_start_on(
        "udoo",
        HostFacts {
            free_disk_bytes: None,
            shutdown_at_unix_ms: Some(START + 10 * 60_000),
        },
        &["n1"],
    );

    // When
    queue.the_daemon_refreshes().await;

    // Then
    let held = queue.held("n1");
    assert_eq!(held.len(), 1);
    assert!(
        held[0].starts_with("held: udoo shutting down at "),
        "{held:?}"
    );
}

#[tokio::test]
async fn the_lane_cap_counts_running_sessions() {
    // Given — cap 2, two sessions running
    let queue = a_queue_of(
        QueueLimits {
            lane_cap: Some(2),
            ..Default::default()
        },
        &["n1", "n2", "n3"],
    );
    queue.the_session_of("n1", SessionLifecycle::Running).await;
    queue.the_session_of("n2", SessionLifecycle::Running).await;

    // When
    queue.the_daemon_refreshes().await;

    // Then
    assert_eq!(queue.held("n3"), vec!["held: lane cap 2/2".to_string()]);
    assert_eq!(
        queue.held("n1"),
        Vec::<String>::new(),
        "a running item is not held"
    );
}
