//! `#queue-truth` 4/12: a session's item state reaches its queue on another daemon, by a direct call,
//! retried and never dropped.
//!
//! Two daemons in one process: **host A** holds the queue (its door and the remote-signals service
//! over an in-memory store), **host B** holds the session (a routing door with an outbox on its own
//! in-memory disk). The route between them is an in-memory call that the test can cut, and time is a
//! clock the test moves.
//!
//! PRD: `docs/ft/coder/1-WIP/PRD-2027-01-01-queue-truth-cross-host-sync.md`.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_changeset_api::api::changeset::{QueueChange, WorkItem};
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_fs_contract::Fs;
use tddy_fs_testing::mem_fs;
use tddy_work_queue::api::state_sync::{
    QueueActivity, QueueActivitySink, QueueHostRoute, RemoteItemSignals, RouteAnnouncement,
    RouteAnnouncer, RouteError, RoutedItemRef, SessionItemRef,
};
use tddy_work_queue::state_sync::{
    RemoteSignalsService, RoutedStateSync, StoreStateSync, SyncOutbox,
};
use tddy_work_queue_rules::item_signals::{lifecycle_signal, SessionLifecycle};

const HOST_A: &str = "host-a";
const HOST_B: &str = "host-b";
const OWNER: &str = "orchestrator-on-a";
const ITEM: &str = "n4";
const START: u64 = 1_798_800_000_000;
const OUTBOX: &str = "/data-b/queue-sync-outbox.json";

// ── the two daemons ──────────────────────────────────────────────────────────────────────────

struct Recorded<T>(Mutex<Vec<T>>);

// By hand: `#[derive(Default)]` would ask `T: Default`, which none of the recorded types is.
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
impl RouteAnnouncer for Recorded<RouteAnnouncement> {
    async fn announce(&self, announcement: RouteAnnouncement) {
        self.0.lock().unwrap().push(announcement);
    }
}

/// The direct call from B to A, which the test can cut.
struct ARouteToHostA {
    service: RemoteSignalsService,
    answering: AtomicBool,
    delivered: Recorded<RemoteItemSignals>,
}

#[async_trait]
impl QueueHostRoute for ARouteToHostA {
    async fn deliver(
        &self,
        queue_daemon_instance_id: &str,
        batch: &RemoteItemSignals,
    ) -> Result<(), RouteError> {
        assert_eq!(
            queue_daemon_instance_id, HOST_A,
            "only host A holds a queue here"
        );
        if !self.answering.load(Ordering::SeqCst) {
            return Err(RouteError("host-a: connection refused".to_string()));
        }
        self.delivered.0.lock().unwrap().push(batch.clone());
        self.service
            .apply(batch)
            .await
            .map(drop)
            .map_err(|e| RouteError(e.to_string()))
    }
}

struct TwoHosts {
    queues_on_a: SessionWorkQueues,
    activities_on_a: Arc<Recorded<QueueActivity>>,
    route: Arc<ARouteToHostA>,
    disk_of_b: Arc<dyn Fs>,
    announced_on_b: Arc<Recorded<RouteAnnouncement>>,
    now: Arc<AtomicU64>,
    b: RoutedStateSync,
}

fn two_hosts() -> TwoHosts {
    // Host A holds the queue, with the item whose session runs on B.
    let disk_of_a = mem_fs();
    let queues_on_a = SessionWorkQueues::with_fs("/data-a/sessions", disk_of_a.clone());
    queues_on_a
        .create_for_session(OWNER, "project-1", START)
        .unwrap();
    queues_on_a
        .update(OWNER, |queue| {
            queue.nodes.push(WorkItem {
                node_id: ITEM.to_string(),
                title: "a node whose session is on host B".to_string(),
                ..Default::default()
            })
        })
        .unwrap();
    let now = Arc::new(AtomicU64::new(START));
    let clock = {
        let now = now.clone();
        Arc::new(move || now.load(Ordering::SeqCst))
    };
    let activities_on_a = Arc::new(Recorded::<QueueActivity>::default());
    let door_on_a = Arc::new(StoreStateSync::new(
        SessionWorkQueues::with_fs("/data-a/sessions", disk_of_a),
        activities_on_a.clone(),
        clock.clone(),
    ));
    let route = Arc::new(ARouteToHostA {
        service: RemoteSignalsService::new(door_on_a),
        answering: AtomicBool::new(true),
        delivered: Recorded::default(),
    });
    // Host B holds the session; its own store holds no queue.
    let disk_of_b = mem_fs();
    let announced_on_b = Arc::new(Recorded::<RouteAnnouncement>::default());
    let b = host_b(&disk_of_b, &route, &announced_on_b, clock);
    TwoHosts {
        queues_on_a,
        activities_on_a,
        route,
        disk_of_b,
        announced_on_b,
        now,
        b,
    }
}

fn host_b(
    disk: &Arc<dyn Fs>,
    route: &Arc<ARouteToHostA>,
    announced: &Arc<Recorded<RouteAnnouncement>>,
    clock: Arc<dyn Fn() -> u64 + Send + Sync>,
) -> RoutedStateSync {
    let local_door = Arc::new(StoreStateSync::new(
        SessionWorkQueues::with_fs("/data-b/sessions", disk.clone()),
        Arc::new(Recorded::<QueueActivity>::default()),
        clock.clone(),
    ));
    RoutedStateSync::new(
        local_door,
        route.clone(),
        SyncOutbox::open(disk.clone(), OUTBOX).unwrap(),
        announced.clone(),
        HOST_B,
        clock,
    )
}

impl TwoHosts {
    async fn the_session_on_b_is(&self, lifecycle: SessionLifecycle) {
        self.b
            .apply(
                &the_item_on_a(),
                &[lifecycle_signal(&lifecycle)],
                "session-lifecycle",
            )
            .await
            .unwrap();
    }

    async fn b_delivers(&self) {
        self.b.deliver_pending().await.unwrap();
    }

    fn host_a_stops_answering(&self) {
        self.route.answering.store(false, Ordering::SeqCst);
    }

    fn host_a_answers_again(&self) {
        self.route.answering.store(true, Ordering::SeqCst);
    }

    fn minutes_pass(&self, minutes: u64) {
        self.now.fetch_add(minutes * 60_000, Ordering::SeqCst);
    }

    fn changes_on_a(&self) -> Vec<QueueChange> {
        self.queues_on_a.read(OWNER).unwrap().unwrap().queue.changes
    }

    fn lifecycle_on_a(&self) -> Option<String> {
        self.queues_on_a
            .read(OWNER)
            .unwrap()
            .unwrap()
            .queue
            .nodes
            .into_iter()
            .find(|item| item.node_id == ITEM)
            .and_then(|item| {
                item.signals
                    .into_iter()
                    .find(|s| s.key == "session.lifecycle")
            })
            .map(|signal| signal.text)
    }
}

fn the_item_on_a() -> RoutedItemRef {
    RoutedItemRef {
        item: SessionItemRef {
            queue_owner_session_id: OWNER.to_string(),
            item_id: ITEM.to_string(),
        },
        queue_daemon_instance_id: HOST_A.to_string(),
    }
}

// ── the tests ────────────────────────────────────────────────────────────────────────────────

#[tokio::test]
async fn a_session_on_another_host_marks_its_item_on_the_queues_host() {
    // Given
    let hosts = two_hosts();

    // When — the session on B waits on a permission prompt, and B delivers
    hosts
        .the_session_on_b_is(SessionLifecycle::WaitingOnPermission)
        .await;
    hosts.b_delivers().await;

    // Then — A's queue records it, and A tells the queue's owner
    assert_eq!(
        hosts.lifecycle_on_a().as_deref(),
        Some("waiting on a permission prompt")
    );
    let activities = hosts.activities_on_a.all();
    assert_eq!(activities.len(), 1);
    assert_eq!(activities[0].queue_owner_session_id, OWNER);
    assert!(hosts.announced_on_b.all().is_empty(), "nothing failed");
}

#[tokio::test]
async fn a_write_the_queue_host_cannot_take_waits_and_is_delivered_when_it_answers() {
    // Given — A does not answer
    let hosts = two_hosts();
    hosts.host_a_stops_answering();
    hosts
        .the_session_on_b_is(SessionLifecycle::WaitingOnQuestion)
        .await;
    hosts.b_delivers().await;
    hosts.b_delivers().await;
    assert_eq!(hosts.lifecycle_on_a(), None, "nothing reached A yet");

    // When — A answers again
    hosts.host_a_answers_again();
    hosts.b_delivers().await;
    hosts.b_delivers().await;

    // Then — delivered once, and acknowledged: nothing is sent again
    assert_eq!(
        hosts.lifecycle_on_a().as_deref(),
        Some("waiting on a question")
    );
    assert_eq!(hosts.route.delivered.all().len(), 1);
    assert_eq!(hosts.changes_on_a().len(), 1);
}

#[tokio::test]
async fn only_the_latest_state_per_item_and_key_is_delivered_after_an_outage() {
    // Given — three states during an outage
    let hosts = two_hosts();
    hosts.host_a_stops_answering();
    hosts
        .the_session_on_b_is(SessionLifecycle::WaitingOnQuestion)
        .await;
    hosts
        .the_session_on_b_is(SessionLifecycle::IdleAfterTurn)
        .await;
    hosts
        .the_session_on_b_is(SessionLifecycle::Ended {
            outcome: "completed".to_string(),
            failed: false,
        })
        .await;

    // When
    hosts.host_a_answers_again();
    hosts.b_delivers().await;

    // Then — A sees one change, straight to the end
    assert_eq!(
        hosts
            .changes_on_a()
            .iter()
            .map(|c| (c.before.clone(), c.after.clone()))
            .collect::<Vec<_>>(),
        vec![(None, Some("ended (completed)".to_string()))]
    );
}

#[tokio::test]
async fn the_outbox_survives_a_restart() {
    // Given — a write waiting when host B stops
    let hosts = two_hosts();
    hosts.host_a_stops_answering();
    hosts
        .the_session_on_b_is(SessionLifecycle::WaitingOnPermission)
        .await;
    drop(hosts.b);

    // When — B starts again over the same disk, and A answers
    let clock = {
        let now = hosts.now.clone();
        Arc::new(move || now.load(Ordering::SeqCst))
    };
    let restarted = host_b(&hosts.disk_of_b, &hosts.route, &hosts.announced_on_b, clock);
    hosts.route.answering.store(true, Ordering::SeqCst);
    restarted.deliver_pending().await.unwrap();

    // Then
    assert_eq!(
        hosts
            .queues_on_a
            .read(OWNER)
            .unwrap()
            .unwrap()
            .queue
            .changes
            .len(),
        1,
        "the waiting write was delivered after the restart"
    );
}

#[tokio::test]
async fn a_route_failing_past_the_window_is_announced_to_the_operator_and_again_on_recovery() {
    // Given — A stops answering
    let hosts = two_hosts();
    hosts.host_a_stops_answering();
    hosts.the_session_on_b_is(SessionLifecycle::Running).await;

    // When — retries fail for one minute, then past two, then A answers
    hosts.b_delivers().await;
    hosts.minutes_pass(1);
    hosts.b_delivers().await;
    let within_the_window = hosts.announced_on_b.all();
    hosts.minutes_pass(2);
    hosts.b_delivers().await;
    hosts.minutes_pass(1);
    hosts.b_delivers().await;
    let while_failing = hosts.announced_on_b.all();
    hosts.host_a_answers_again();
    hosts.b_delivers().await;

    // Then — nothing inside the window, one announcement past it, one on recovery
    assert!(within_the_window.is_empty());
    assert_eq!(
        while_failing,
        vec![RouteAnnouncement::Failing {
            queue_daemon_instance_id: HOST_A.to_string(),
            since_unix_ms: START,
            reason: "host-a: connection refused".to_string(),
        }]
    );
    assert_eq!(
        hosts.announced_on_b.all().last(),
        Some(&RouteAnnouncement::Recovered {
            queue_daemon_instance_id: HOST_A.to_string()
        })
    );
    assert_eq!(hosts.announced_on_b.all().len(), 2);
}

#[tokio::test]
async fn a_repeated_delivery_is_applied_once() {
    // Given
    let hosts = two_hosts();
    let batch = RemoteItemSignals {
        item: the_item_on_a().item,
        writes: vec![lifecycle_signal(&SessionLifecycle::Running)],
        source: "session-lifecycle".to_string(),
        origin_daemon_instance_id: HOST_B.to_string(),
        sequence: 7,
    };

    // When — the same batch arrives twice
    hosts.route.deliver(HOST_A, &batch).await.unwrap();
    hosts.route.deliver(HOST_A, &batch).await.unwrap();

    // Then
    assert_eq!(hosts.changes_on_a().len(), 1);
    assert_eq!(hosts.lifecycle_on_a().as_deref(), Some("running"));
}
