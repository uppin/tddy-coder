//! `#queue-truth` 12/12: master's health and base freshness hold and release items' readiness.
//!
//! The inbox's view of the trunk is a fake the test sets; the queue is a real door over an in-memory
//! store.
//!
//! Product doc: `docs/ft/coder/pr-stacking.md` (The trunk's health and base freshness hold items).

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_changeset_api::api::changeset::{AssignedPr, BadgeTone, TrunkChecks, WorkItem, WorkQueue};
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_fs_testing::mem_fs;
use tddy_work_queue::api::state_sync::{
    QueueActivity, QueueActivitySink, TrunkReading, TrunkReadings,
};
use tddy_work_queue::state_sync::{QueueTrunkSync, StoreStateSync};

const OWNER: &str = "orchestrator";
const NOW: u64 = 1_798_800_000_000;

struct TheInbox(Mutex<TrunkReading>);

#[async_trait]
impl TrunkReadings for TheInbox {
    async fn read_trunk(&self, _owner: &str) -> Result<TrunkReading, String> {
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
    inbox: Arc<TheInbox>,
    activities: Arc<Activities>,
    sync: QueueTrunkSync,
}

fn a_reading(tip: &str, checks: TrunkChecks) -> TrunkReading {
    TrunkReading {
        branch: "master".to_string(),
        tip_sha: tip.to_string(),
        checks,
        behind: BTreeSet::new(),
    }
}

/// n1 has an open PR, n2 is only planned.
fn a_queue_with_one_open_pr() -> AWorld {
    let fs = mem_fs();
    let queues = SessionWorkQueues::with_fs("/data/sessions", fs.clone());
    queues.create_for_session(OWNER, "project-1", NOW).unwrap();
    queues
        .update(OWNER, |queue| {
            queue.nodes.push(WorkItem {
                node_id: "n1".to_string(),
                pr: Some(AssignedPr {
                    number: 1708,
                    url: "https://github.com/uppin/tddy-coder/pull/1708".to_string(),
                    head_branch: "feature/queue-truth/trunk-readiness".to_string(),
                }),
                ..Default::default()
            });
            queue.nodes.push(WorkItem {
                node_id: "n2".to_string(),
                ..Default::default()
            });
        })
        .unwrap();
    let clock: Arc<dyn Fn() -> u64 + Send + Sync> = Arc::new(|| NOW);
    let activities = Arc::new(Activities::default());
    let inbox = Arc::new(TheInbox(Mutex::new(a_reading(
        "aaa111",
        TrunkChecks::Green,
    ))));
    let sync = QueueTrunkSync::new(
        SessionWorkQueues::with_fs("/data/sessions", fs.clone()),
        Arc::new(StoreStateSync::new(
            SessionWorkQueues::with_fs("/data/sessions", fs),
            activities.clone(),
            clock.clone(),
        )),
        inbox.clone(),
        clock,
    );
    AWorld {
        queues,
        inbox,
        activities,
        sync,
    }
}

impl AWorld {
    fn github_reports(&self, reading: TrunkReading) {
        *self.inbox.0.lock().unwrap() = reading;
    }

    async fn the_daemon_refreshes(&self) {
        self.sync.refresh(OWNER).await.unwrap();
    }

    fn queue(&self) -> WorkQueue {
        self.queues.read(OWNER).unwrap().unwrap().queue
    }

    fn signal(&self, item: &str, key: &str) -> Option<(String, BadgeTone)> {
        self.queue()
            .nodes
            .into_iter()
            .find(|i| i.node_id == item)
            .and_then(|i| i.signals.into_iter().find(|s| s.key == key))
            .map(|s| (s.text, s.tone))
    }

    fn activity_count(&self) -> usize {
        self.activities.0.lock().unwrap().len()
    }
}

fn red(failing: &[&str]) -> TrunkChecks {
    TrunkChecks::Red {
        failing: failing.iter().map(|f| f.to_string()).collect(),
    }
}

#[tokio::test]
async fn a_red_trunk_holds_items_with_open_prs_and_is_announced() {
    // Given
    let world = a_queue_with_one_open_pr();
    world.the_daemon_refreshes().await;
    let before = world.activity_count();

    // When — master's checks fail
    world.github_reports(a_reading("aaa111", red(&["Rust tests"])));
    world.the_daemon_refreshes().await;

    // Then — the queue keeps the trunk red since now; n1 is held, n2 (no PR) is not
    let trunk = world.queue().trunk.expect("the queue keeps its trunk");
    assert_eq!(trunk.red_since_unix_ms, Some(NOW));
    let (text, tone) = world.signal("n1", "trunk.red").expect("n1 is held");
    assert!(text.contains("Rust tests"), "{text}");
    assert_eq!(tone, BadgeTone::Danger);
    assert_eq!(world.signal("n2", "trunk.red"), None);
    assert!(world.activity_count() > before);
}

#[tokio::test]
async fn a_green_trunk_releases_the_hold() {
    // Given — red
    let world = a_queue_with_one_open_pr();
    world.github_reports(a_reading("aaa111", red(&["Rust tests"])));
    world.the_daemon_refreshes().await;

    // When — a fix lands and master is green
    world.github_reports(a_reading("bbb222", TrunkChecks::Green));
    world.the_daemon_refreshes().await;

    // Then
    assert_eq!(world.signal("n1", "trunk.red"), None);
    assert_eq!(world.queue().trunk.and_then(|t| t.red_since_unix_ms), None);
}

#[tokio::test]
async fn a_trunk_commit_marks_items_behind_it() {
    // Given
    let world = a_queue_with_one_open_pr();
    world.the_daemon_refreshes().await;

    // When — commits land on master that n1 has not taken
    world.github_reports(TrunkReading {
        behind: BTreeSet::from(["n1".to_string()]),
        ..a_reading("ccc333", TrunkChecks::Running)
    });
    world.the_daemon_refreshes().await;

    // Then
    assert_eq!(
        world
            .signal("n1", "trunk.behind")
            .map(|(text, _)| text)
            .as_deref(),
        Some("behind master")
    );
    assert_eq!(
        world.queue().trunk.map(|t| t.tip_sha).as_deref(),
        Some("ccc333")
    );
}

#[tokio::test]
async fn an_unchanged_trunk_writes_nothing() {
    // Given
    let world = a_queue_with_one_open_pr();
    world.the_daemon_refreshes().await;
    let before = world.queue();
    let announced = world.activity_count();

    // When
    world.the_daemon_refreshes().await;

    // Then
    assert_eq!(world.queue(), before);
    assert_eq!(world.activity_count(), announced);
}
