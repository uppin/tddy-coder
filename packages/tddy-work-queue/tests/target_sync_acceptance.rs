//! `#queue-truth` 5/12: a Coder-target session's item state reaches its queue, and a stalled event
//! feed shows on the item.
//!
//! The target is in memory: its item-state file, its hook log's size and the follower's offset, each
//! set by the test; reads can be made to fail. The queue is a real door over an in-memory store; the
//! clock is moved by hand.
//!
//! PRD: `docs/ft/coder/1-WIP/PRD-2027-01-01-queue-truth-target-sync.md`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_changeset_api::api::changeset::{BadgeTone, ItemSignal, WorkItem, WorkQueue};
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_fs_testing::mem_fs;
use tddy_work_queue::api::state_sync::{
    FeedAnnouncement, FeedAnnouncer, FollowerProgress, QueueActivity, QueueActivitySink,
    SessionItemRef, TargetFiles,
};
use tddy_work_queue::state_sync::{StoreStateSync, TargetStateParts, TargetStateReconciler};

const OWNER: &str = "orchestrator";
const SESSION: &str = "session-on-a-coder-target";
const ITEM: &str = "n5";
const START: u64 = 1_798_800_000_000;

// ── the target and the queue ─────────────────────────────────────────────────────────────────

#[derive(Default)]
struct ATarget {
    state_file: Mutex<Option<String>>,
    log_size: AtomicU64,
    follower_offset: AtomicU64,
    read_failure: Mutex<Option<String>>,
}

#[async_trait]
impl TargetFiles for ATarget {
    async fn read_state_file(&self) -> Result<Option<String>, String> {
        match self.read_failure.lock().unwrap().clone() {
            Some(reason) => Err(reason),
            None => Ok(self.state_file.lock().unwrap().clone()),
        }
    }
    async fn hook_log_size(&self) -> Result<u64, String> {
        match self.read_failure.lock().unwrap().clone() {
            Some(reason) => Err(reason),
            None => Ok(self.log_size.load(Ordering::SeqCst)),
        }
    }
}

impl FollowerProgress for ATarget {
    fn offset(&self) -> u64 {
        self.follower_offset.load(Ordering::SeqCst)
    }
}

struct Recorded<T>(Mutex<Vec<T>>);

impl<T> Default for Recorded<T> {
    fn default() -> Self {
        Self(Mutex::new(Vec::new()))
    }
}

impl<T: Clone> Recorded<T> {
    fn all(&self) -> Vec<T> {
        self.0.lock().unwrap().clone()
    }
}

#[async_trait]
impl QueueActivitySink for Recorded<QueueActivity> {
    async fn announce(&self, activity: QueueActivity) {
        self.0.lock().unwrap().push(activity);
    }
}

#[async_trait]
impl FeedAnnouncer for Recorded<FeedAnnouncement> {
    async fn announce(&self, announcement: FeedAnnouncement) {
        self.0.lock().unwrap().push(announcement);
    }
}

struct AWorld {
    target: Arc<ATarget>,
    queues: SessionWorkQueues,
    activities: Arc<Recorded<QueueActivity>>,
    operator: Arc<Recorded<FeedAnnouncement>>,
    now: Arc<AtomicU64>,
    reconciler: TargetStateReconciler,
}

fn a_target_session_with_an_item() -> AWorld {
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
    let activities = Arc::new(Recorded::<QueueActivity>::default());
    let operator = Arc::new(Recorded::<FeedAnnouncement>::default());
    let target = Arc::new(ATarget::default());
    let reconciler = TargetStateReconciler::new(TargetStateParts {
        session_id: SESSION.to_string(),
        item: SessionItemRef {
            queue_owner_session_id: OWNER.to_string(),
            item_id: ITEM.to_string(),
        },
        files: target.clone(),
        follower: target.clone(),
        door: Arc::new(StoreStateSync::new(
            SessionWorkQueues::with_fs("/data/sessions", fs),
            activities.clone(),
            clock.clone(),
        )),
        announcer: operator.clone(),
        clock,
    });
    AWorld {
        target,
        queues,
        activities,
        operator,
        now,
        reconciler,
    }
}

impl AWorld {
    fn the_target_writes(&self, state_file: &str) {
        *self.target.state_file.lock().unwrap() = Some(state_file.to_string());
    }

    fn the_hook_log_holds(&self, bytes: u64) {
        self.target.log_size.store(bytes, Ordering::SeqCst);
    }

    fn the_follower_has_read(&self, bytes: u64) {
        self.target.follower_offset.store(bytes, Ordering::SeqCst);
    }

    fn reads_fail_with(&self, reason: Option<&str>) {
        *self.target.read_failure.lock().unwrap() = reason.map(str::to_string);
    }

    fn seconds_pass(&self, seconds: u64) {
        self.now.fetch_add(seconds * 1000, Ordering::SeqCst);
    }

    async fn the_daemon_reads_the_target(&self) {
        self.reconciler.reconcile().await.unwrap();
    }

    fn queue(&self) -> WorkQueue {
        self.queues.read(OWNER).unwrap().unwrap().queue
    }

    fn signal(&self, key: &str) -> Option<ItemSignal> {
        self.queue()
            .nodes
            .into_iter()
            .find(|item| item.node_id == ITEM)
            .and_then(|item| item.signals.into_iter().find(|s| s.key == key))
    }
}

fn a_state_file_reporting(text: &str) -> String {
    format!(
        r#"{{"version":1,"written_at_unix_ms":{START},"signals":[{{"key":"report.status","text":"{text}","tone":"info"}}]}}"#
    )
}

// ── the tests ────────────────────────────────────────────────────────────────────────────────

#[tokio::test]
async fn a_coder_target_sessions_state_file_reaches_its_item() {
    // Given — the target reported its status; the follower is caught up
    let world = a_target_session_with_an_item();
    world.the_target_writes(&a_state_file_reporting("red phase done"));

    // When
    world.the_daemon_reads_the_target().await;

    // Then
    assert_eq!(
        world
            .signal("report.status")
            .map(|s| (s.text, s.tone, s.source)),
        Some((
            "red phase done".to_string(),
            BadgeTone::Info,
            "target-state".to_string()
        ))
    );
    assert_eq!(world.activities.all().len(), 1);
}

#[tokio::test]
async fn an_unchanged_state_file_writes_nothing() {
    // Given
    let world = a_target_session_with_an_item();
    world.the_target_writes(&a_state_file_reporting("red phase done"));
    world.the_daemon_reads_the_target().await;
    let before = world.queue();

    // When
    world.the_daemon_reads_the_target().await;

    // Then
    assert_eq!(world.queue(), before);
    assert_eq!(world.activities.all().len(), 1);
}

#[tokio::test]
async fn a_follower_behind_the_hook_log_for_a_minute_marks_the_item_events_stalled() {
    // Given — the log grows past what the follower delivered
    let world = a_target_session_with_an_item();
    world.the_hook_log_holds(4096);
    world.the_follower_has_read(1024);
    world.the_daemon_reads_the_target().await;
    assert_eq!(world.signal("session.events"), None, "not yet a minute");

    // When
    world.seconds_pass(61);
    world.the_daemon_reads_the_target().await;

    // Then — on the item, and told to the operator, once
    let stalled = world
        .signal("session.events")
        .expect("the stall shows on the item");
    assert!(
        stalled.text.starts_with("events stalled since"),
        "{}",
        stalled.text
    );
    assert_eq!(stalled.tone, BadgeTone::Danger);
    world.seconds_pass(30);
    world.the_daemon_reads_the_target().await;
    assert!(matches!(
        world.operator.all().as_slice(),
        [FeedAnnouncement::Stalled { session_id, since_unix_ms, .. }]
            if session_id == SESSION && *since_unix_ms == START
    ));
}

#[tokio::test]
async fn a_caught_up_follower_clears_the_stall_and_announces_recovery() {
    // Given — a stalled feed
    let world = a_target_session_with_an_item();
    world.the_hook_log_holds(4096);
    world.the_follower_has_read(1024);
    world.the_daemon_reads_the_target().await;
    world.seconds_pass(61);
    world.the_daemon_reads_the_target().await;

    // When — the follower catches up
    world.the_follower_has_read(4096);
    world.the_daemon_reads_the_target().await;

    // Then
    assert_eq!(world.signal("session.events"), None);
    assert_eq!(
        world.operator.all().last(),
        Some(&FeedAnnouncement::Recovered {
            session_id: SESSION.to_string()
        })
    );
    assert_eq!(world.operator.all().len(), 2);
}

#[tokio::test]
async fn reads_failing_past_two_minutes_are_announced() {
    // Given
    let world = a_target_session_with_an_item();
    world.reads_fail_with(Some("coder ssh: connection timed out"));
    world.the_daemon_reads_the_target().await;

    // When
    world.seconds_pass(121);
    world.the_daemon_reads_the_target().await;

    // Then
    let stalled = world
        .signal("session.events")
        .expect("the stall shows on the item");
    assert!(
        stalled.text.contains("coder ssh: connection timed out")
            || world.operator.all().iter().any(|a| matches!(
                a,
                FeedAnnouncement::Stalled { reason, .. } if reason.contains("connection timed out")
            )),
        "the read error is named: {stalled:?} / {:?}",
        world.operator.all()
    );
    assert_eq!(world.operator.all().len(), 1);
}
