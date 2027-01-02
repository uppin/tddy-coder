//! `#queue-truth` 5/12 over 4/12: a Coder-target session whose item is in a queue on another daemon.
//!
//! The reconciler writes through the routing door, which keeps each batch in its outbox for the
//! direct call to the queue's host — so a read that finds nothing new must send nothing.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_fs_testing::mem_fs;
use tddy_work_queue::api::state_sync::{
    FeedAnnouncement, FeedAnnouncer, FollowerProgress, QueueActivity, QueueActivitySink,
    QueueHostRoute, RemoteItemSignals, RouteAnnouncement, RouteAnnouncer, RouteError,
    SessionItemRef, TargetFiles,
};
use tddy_work_queue::state_sync::{
    RoutedItemDoor, RoutedStateSync, StoreStateSync, SyncOutbox, TargetStateParts,
    TargetStateReconciler,
};

const THIS_DAEMON: &str = "host-b";
const QUEUE_DAEMON: &str = "host-a";
const START: u64 = 1_798_800_000_000;

/// A target that has written one report and whose hook log is fully followed.
struct AQuietTarget;

#[async_trait]
impl TargetFiles for AQuietTarget {
    async fn read_state_file(&self) -> Result<Option<String>, String> {
        Ok(Some(format!(
            r#"{{"version":1,"written_at_unix_ms":{START},"signals":[{{"key":"report.status","text":"green","tone":"success"}}]}}"#
        )))
    }
    async fn hook_log_size(&self) -> Result<u64, String> {
        Ok(0)
    }
}

impl FollowerProgress for AQuietTarget {
    fn offset(&self) -> u64 {
        0
    }
}

struct NoOneIsTold;

#[async_trait]
impl FeedAnnouncer for NoOneIsTold {
    async fn announce(&self, _: FeedAnnouncement) {}
}

#[async_trait]
impl QueueActivitySink for NoOneIsTold {
    async fn announce(&self, _: QueueActivity) {}
}

#[async_trait]
impl RouteAnnouncer for NoOneIsTold {
    async fn announce(&self, _: RouteAnnouncement) {}
}

/// The direct call to the queue's host, keeping what it was given.
#[derive(Default)]
struct ARouteThatRecords(Mutex<Vec<RemoteItemSignals>>);

#[async_trait]
impl QueueHostRoute for ARouteThatRecords {
    async fn deliver(&self, _: &str, batch: &RemoteItemSignals) -> Result<(), RouteError> {
        self.0.lock().unwrap().push(batch.clone());
        Ok(())
    }
}

struct AnotherDaemonsQueue {
    route: Arc<ARouteThatRecords>,
    routed: Arc<RoutedStateSync>,
    reconciler: TargetStateReconciler,
}

fn a_target_session_whose_queue_is_on_another_daemon() -> AnotherDaemonsQueue {
    let disk = mem_fs();
    let clock: Arc<dyn Fn() -> u64 + Send + Sync> = Arc::new(|| START);
    let route = Arc::new(ARouteThatRecords::default());
    let routed = Arc::new(RoutedStateSync::new(
        Arc::new(StoreStateSync::new(
            SessionWorkQueues::with_fs("/data-b/sessions", disk.clone()),
            Arc::new(NoOneIsTold),
            clock.clone(),
        )),
        route.clone(),
        SyncOutbox::open(disk, "/data-b/queue-sync-outbox.json").unwrap(),
        Arc::new(NoOneIsTold),
        THIS_DAEMON,
        clock.clone(),
    ));
    let reconciler = TargetStateReconciler::new(TargetStateParts {
        session_id: "session-on-a-coder-target".to_string(),
        item: SessionItemRef {
            queue_owner_session_id: "orchestrator-on-a".to_string(),
            item_id: "session:session-on-a-coder-target".to_string(),
        },
        files: Arc::new(AQuietTarget),
        follower: Arc::new(AQuietTarget),
        door: Arc::new(RoutedItemDoor::new(routed.clone(), QUEUE_DAEMON)),
        announcer: Arc::new(NoOneIsTold),
        clock,
    });
    AnotherDaemonsQueue {
        route,
        routed,
        reconciler,
    }
}

impl AnotherDaemonsQueue {
    async fn the_daemon_reads_the_target_and_sends(&self) {
        self.reconciler.reconcile().await.unwrap();
        self.routed.deliver_pending().await.unwrap();
    }

    fn batches_sent(&self) -> Vec<RemoteItemSignals> {
        self.route.0.lock().unwrap().clone()
    }
}

#[tokio::test]
async fn a_state_file_for_a_queue_on_another_daemon_is_sent_to_it_named_by_its_session() {
    // Given
    let world = a_target_session_whose_queue_is_on_another_daemon();

    // When
    world.the_daemon_reads_the_target_and_sends().await;

    // Then
    let sent = world.batches_sent();
    let report = sent
        .iter()
        .find(|batch| batch.writes.iter().any(|w| w.key == "report.status"))
        .expect("the report is sent");
    assert_eq!(
        (
            report.item.queue_owner_session_id.as_str(),
            report.item.item_id.as_str(),
            report.source.as_str(),
            report.origin_daemon_instance_id.as_str(),
        ),
        (
            "orchestrator-on-a",
            "session:session-on-a-coder-target",
            "target-state",
            THIS_DAEMON
        )
    );
}

#[tokio::test]
async fn a_read_that_finds_nothing_new_sends_nothing_to_the_queues_daemon() {
    // Given — one state read and sent
    let world = a_target_session_whose_queue_is_on_another_daemon();
    world.the_daemon_reads_the_target_and_sends().await;
    let before = world.batches_sent().len();

    // When — the same state is read again, twice
    world.the_daemon_reads_the_target_and_sends().await;
    world.the_daemon_reads_the_target_and_sends().await;

    // Then
    assert_eq!(world.batches_sent().len(), before);
}
