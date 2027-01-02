//! `#queue-truth` 1/12: the queue records its items' session lifecycle and announces each change.
//!
//! The door ([`StoreStateSync`]) runs over an in-memory store; the lifecycle source
//! ([`QueueLifecycleSync`]) is driven as the daemon's bus adapter drives it. What the queue's owner
//! is told is caught by a recording sink.
//!
//! PRD: `docs/ft/coder/1-WIP/PRD-2027-01-01-queue-truth-state-sync.md`.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_changeset_api::api::changeset::{BadgeTone, ItemSignal, WorkItem, WorkQueue};
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_fs_testing::mem_fs;
use tddy_work_queue::api::state_sync::{
    QueueActivity, QueueActivitySink, SessionItemRef, SessionItemResolver,
};
use tddy_work_queue::state_sync::{QueueLifecycleSync, StoreStateSync};
use tddy_work_queue_rules::item_signals::SessionLifecycle;

const OWNER: &str = "orchestrator-session";
const WORKER: &str = "worker-session";
const ITEM: &str = "n1";
const NOW: u64 = 1_798_800_000_000;

// ── the world ────────────────────────────────────────────────────────────────────────────────

#[derive(Default)]
struct RecordingSink(Mutex<Vec<QueueActivity>>);

#[async_trait]
impl QueueActivitySink for RecordingSink {
    async fn announce(&self, activity: QueueActivity) {
        self.0.lock().unwrap().push(activity);
    }
}

#[derive(Default)]
struct Sessions(BTreeMap<String, SessionItemRef>);

impl SessionItemResolver for Sessions {
    fn item_of(&self, session_id: &str) -> Option<SessionItemRef> {
        self.0.get(session_id).cloned()
    }
}

struct AQueueWithAWorker {
    queues: SessionWorkQueues,
    sink: Arc<RecordingSink>,
    lifecycle: QueueLifecycleSync,
}

/// A queue owned by [`OWNER`] holding one item, [`ITEM`], whose session is [`WORKER`].
fn a_queue_with_a_worker() -> AQueueWithAWorker {
    let fs = mem_fs();
    let queues = SessionWorkQueues::with_fs("/data/sessions", fs.clone());
    queues.create_for_session(OWNER, "project-1", NOW).unwrap();
    queues
        .update(OWNER, |queue| {
            queue.nodes.push(WorkItem {
                node_id: ITEM.to_string(),
                title: "the foundation".to_string(),
                session_id: Some(WORKER.to_string()),
                ..Default::default()
            })
        })
        .unwrap();
    let sink = Arc::new(RecordingSink::default());
    let door = Arc::new(StoreStateSync::new(
        SessionWorkQueues::with_fs("/data/sessions", fs),
        sink.clone(),
        Arc::new(|| NOW),
    ));
    let sessions = Sessions(BTreeMap::from([(
        WORKER.to_string(),
        SessionItemRef {
            queue_owner_session_id: OWNER.to_string(),
            item_id: ITEM.to_string(),
        },
    )]));
    AQueueWithAWorker {
        queues,
        sink,
        lifecycle: QueueLifecycleSync::new(door, Arc::new(sessions)),
    }
}

impl AQueueWithAWorker {
    async fn the_worker_is(&self, lifecycle: SessionLifecycle) {
        self.a_session_is(WORKER, lifecycle).await;
    }

    async fn a_session_is(&self, session_id: &str, lifecycle: SessionLifecycle) {
        self.lifecycle
            .on_lifecycle(session_id, &lifecycle)
            .await
            .unwrap();
    }

    fn queue(&self) -> WorkQueue {
        self.queues.read(OWNER).unwrap().unwrap().queue
    }

    fn the_items_signals(&self) -> Vec<ItemSignal> {
        self.queue()
            .nodes
            .into_iter()
            .find(|item| item.node_id == ITEM)
            .unwrap()
            .signals
    }

    fn announced(&self) -> Vec<QueueActivity> {
        self.sink.0.lock().unwrap().clone()
    }
}

fn lifecycle_signal(text: &str, tone: BadgeTone) -> ItemSignal {
    ItemSignal {
        key: "session.lifecycle".to_string(),
        text: text.to_string(),
        tone,
        source: "session-lifecycle".to_string(),
        since_unix_ms: NOW,
    }
}

// ── the tests ────────────────────────────────────────────────────────────────────────────────

#[tokio::test]
async fn a_session_waiting_on_a_permission_prompt_marks_its_item_and_tells_the_queue_owner() {
    // Given
    let world = a_queue_with_a_worker();
    let revision_before = world.queue().revision;

    // When
    world
        .the_worker_is(SessionLifecycle::WaitingOnPermission)
        .await;

    // Then
    assert_eq!(
        world.the_items_signals(),
        vec![lifecycle_signal(
            "waiting on a permission prompt",
            BadgeTone::Warning
        )]
    );
    let queue = world.queue();
    assert_eq!(queue.revision, revision_before + 1);
    assert_eq!(queue.changes.len(), 1);
    let change = &queue.changes[0];
    assert_eq!(
        (
            change.revision,
            change.item_id.as_str(),
            change.key.as_str(),
            change.before.as_deref(),
            change.after.as_deref(),
            change.source.as_str()
        ),
        (
            revision_before + 1,
            ITEM,
            "session.lifecycle",
            None,
            Some("waiting on a permission prompt"),
            "session-lifecycle"
        )
    );
    let announced = world.announced();
    assert_eq!(announced.len(), 1, "one activity per change");
    assert_eq!(announced[0].queue_owner_session_id, OWNER);
    assert!(announced[0].wakes_the_owner, "a wait wakes the owner");
    assert!(
        announced[0].text.contains(ITEM)
            && announced[0].text.contains("waiting on a permission prompt"),
        "the activity names the item and what it became: {}",
        announced[0].text
    );
    assert_eq!(announced[0].change, *change);
}

#[tokio::test]
async fn the_same_state_reported_again_writes_nothing_and_announces_nothing() {
    // Given
    let world = a_queue_with_a_worker();
    world
        .the_worker_is(SessionLifecycle::WaitingOnQuestion)
        .await;
    let queue_before = world.queue();

    // When
    world
        .the_worker_is(SessionLifecycle::WaitingOnQuestion)
        .await;

    // Then
    assert_eq!(world.queue(), queue_before);
    assert_eq!(
        world.announced().len(),
        1,
        "only the first report was announced"
    );
}

#[tokio::test]
async fn a_session_that_ends_replaces_its_waiting_signal() {
    // Given
    let world = a_queue_with_a_worker();
    world
        .the_worker_is(SessionLifecycle::WaitingOnPermission)
        .await;

    // When
    world
        .the_worker_is(SessionLifecycle::Ended {
            outcome: "exited with status 1".to_string(),
            failed: true,
        })
        .await;

    // Then
    assert_eq!(
        world.the_items_signals(),
        vec![lifecycle_signal(
            "ended (exited with status 1)",
            BadgeTone::Danger
        )]
    );
    let changes = world.queue().changes;
    assert_eq!(changes.len(), 2);
    assert_eq!(
        (changes[1].before.as_deref(), changes[1].after.as_deref()),
        (
            Some("waiting on a permission prompt"),
            Some("ended (exited with status 1)")
        )
    );
    assert!(
        world.announced()[1].wakes_the_owner,
        "a failed end wakes the owner"
    );
}

#[tokio::test]
async fn a_session_idle_after_its_turn_is_shown_idle_and_does_not_wake_the_owner() {
    // Given
    let world = a_queue_with_a_worker();
    world.the_worker_is(SessionLifecycle::Running).await;

    // When
    world.the_worker_is(SessionLifecycle::IdleAfterTurn).await;

    // Then
    assert_eq!(
        world.the_items_signals(),
        vec![lifecycle_signal("idle after its turn", BadgeTone::Info)]
    );
    let announced = world.announced();
    assert_eq!(announced.len(), 2);
    assert!(
        !announced[1].wakes_the_owner,
        "an idle session is recorded, not woken on"
    );
}

#[tokio::test]
async fn a_usage_limited_session_marks_its_item_and_wakes_the_owner() {
    // `#queue-truth` 8/12: a worker stopped by a usage limit sat three hours with nothing saying so.
    // Given
    let world = a_queue_with_a_worker();
    world.the_worker_is(SessionLifecycle::Running).await;

    // When
    world
        .the_worker_is(SessionLifecycle::UsageLimited {
            resets_at: Some("15:00".to_string()),
            resets_at_unix_ms: None,
        })
        .await;

    // Then
    assert_eq!(
        world.the_items_signals(),
        vec![lifecycle_signal(
            "stopped by a usage limit — resets 15:00",
            BadgeTone::Danger
        )]
    );
    let announced = world.announced();
    assert_eq!(announced.len(), 2);
    assert!(announced[1].wakes_the_owner);
}

#[tokio::test]
async fn a_usage_limits_reset_instant_is_a_signal_of_its_own_until_the_next_lifecycle() {
    // Given a worker stopped by a usage limit that named its reset
    let world = a_queue_with_a_worker();
    world
        .the_worker_is(SessionLifecycle::UsageLimited {
            resets_at: Some("15:00".to_string()),
            resets_at_unix_ms: Some(1_798_815_600_000),
        })
        .await;
    let while_limited = world.the_items_signals();

    // When its next turn starts
    world.the_worker_is(SessionLifecycle::Running).await;

    // Then the instant was recorded as a signal, and the next turn cleared it
    assert_eq!(
        while_limited
            .iter()
            .map(|signal| (signal.key.as_str(), signal.text.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (
                "session.lifecycle",
                "stopped by a usage limit — resets 15:00"
            ),
            ("usage_limit.resets_at", "1798815600000"),
        ]
    );
    assert_eq!(
        world.the_items_signals(),
        vec![lifecycle_signal("running", BadgeTone::Info)]
    );
}

#[tokio::test]
async fn a_usage_limit_that_named_no_time_records_no_instant() {
    // Given
    let world = a_queue_with_a_worker();

    // When
    world
        .the_worker_is(SessionLifecycle::UsageLimited {
            resets_at: None,
            resets_at_unix_ms: None,
        })
        .await;

    // Then
    assert_eq!(
        world.the_items_signals(),
        vec![lifecycle_signal(
            "stopped by a usage limit",
            BadgeTone::Danger
        )]
    );
}

#[tokio::test]
async fn a_session_of_no_work_item_changes_no_queue() {
    // Given
    let world = a_queue_with_a_worker();
    let queue_before = world.queue();

    // When
    world
        .a_session_is("a-session-of-no-item", SessionLifecycle::WaitingOnQuestion)
        .await;

    // Then
    assert_eq!(world.queue(), queue_before);
    assert!(world.announced().is_empty());
}
