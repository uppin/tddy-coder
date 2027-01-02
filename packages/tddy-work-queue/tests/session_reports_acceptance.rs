//! `#queue-truth` 11/12: a session reports its progress to its own work item, across hosts.
//!
//! Two daemons in one process, as in `cross_host_sync_acceptance.rs`: host A holds the queue, host B
//! the reporting session; the route between them can be cut.
//!
//! Product doc: `docs/ft/coder/pr-stacking.md` (A session reports to its own item).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_changeset_api::api::changeset::{BadgeTone, WorkItem, WorkQueue};
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_fs_contract::Fs;
use tddy_fs_testing::mem_fs;
use tddy_work_queue::api::state_sync::{
    QueueActivity, QueueActivitySink, QueueHostRoute, QueueStateSync, RemoteItemSignals,
    RouteAnnouncement, RouteAnnouncer, RouteError, RoutedItemRef, SessionItemRef, StateSyncError,
};
use tddy_work_queue::state_sync::{
    RemoteSignalsService, RoutedStateSync, SessionReports, StoreStateSync, SyncOutbox,
};
use tddy_work_queue_rules::item_reports::{ItemReport, ReportBadge};

const HOST_A: &str = "host-a";
const HOST_B: &str = "host-b";
const OWNER: &str = "orchestrator";
const WORKER: &str = "worker";
const ITEM: &str = "n11";
const NOW: u64 = 1_798_800_000_000;

struct Recorded<T>(Mutex<Vec<T>>);

// By hand: `#[derive(Default)]` would ask `T: Default`, which none of the recorded types is.
impl<T> Default for Recorded<T> {
    fn default() -> Self {
        Self(Mutex::new(Vec::new()))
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

struct ARouteToHostA {
    service: RemoteSignalsService,
    answering: AtomicBool,
}

#[async_trait]
impl QueueHostRoute for ARouteToHostA {
    async fn deliver(&self, _host: &str, batch: &RemoteItemSignals) -> Result<(), RouteError> {
        if !self.answering.load(Ordering::SeqCst) {
            return Err(RouteError("host-a: connection refused".to_string()));
        }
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
    reports_on_a: SessionReports,
    reports_on_b: SessionReports,
}

fn two_hosts() -> TwoHosts {
    let clock: Arc<dyn Fn() -> u64 + Send + Sync> = Arc::new(|| NOW);
    let disk_of_a = mem_fs();
    let queues_on_a = SessionWorkQueues::with_fs("/data-a/sessions", disk_of_a.clone());
    queues_on_a
        .create_for_session(OWNER, "project-1", NOW)
        .unwrap();
    queues_on_a
        .update(OWNER, |queue| {
            queue.nodes.push(WorkItem {
                node_id: ITEM.to_string(),
                session_id: Some(WORKER.to_string()),
                ..Default::default()
            })
        })
        .unwrap();
    let activities_on_a = Arc::new(Recorded::<QueueActivity>::default());
    let door_on_a = Arc::new(StoreStateSync::new(
        SessionWorkQueues::with_fs("/data-a/sessions", disk_of_a.clone()),
        activities_on_a.clone(),
        clock.clone(),
    ));
    let route = Arc::new(ARouteToHostA {
        service: RemoteSignalsService::new(door_on_a.clone()),
        answering: AtomicBool::new(true),
    });
    let routed =
        |disk: Arc<dyn Fs>, root: &str, this_host: &str, local: Arc<dyn QueueStateSync>| {
            Arc::new(RoutedStateSync::new(
                local,
                route.clone(),
                SyncOutbox::open(disk, format!("{root}/queue-sync-outbox.json")).unwrap(),
                Arc::new(Recorded::<RouteAnnouncement>::default()),
                this_host,
                clock.clone(),
            ))
        };
    let reports_on_a = SessionReports::new(routed(disk_of_a, "/data-a", HOST_A, door_on_a));
    let disk_of_b = mem_fs();
    let door_on_b = Arc::new(StoreStateSync::new(
        SessionWorkQueues::with_fs("/data-b/sessions", disk_of_b.clone()),
        Arc::new(Recorded::<QueueActivity>::default()),
        clock.clone(),
    ));
    let reports_on_b = SessionReports::new(routed(disk_of_b, "/data-b", HOST_B, door_on_b));
    TwoHosts {
        queues_on_a,
        activities_on_a,
        route,
        reports_on_a,
        reports_on_b,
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

fn red_phase_done() -> ItemReport {
    ItemReport {
        status: Some("red phase done: 6 failing tests".to_string()),
        note: Some("contract pushed".to_string()),
        badges: vec![ReportBadge {
            key: "phase".to_string(),
            text: "red".to_string(),
            tone: BadgeTone::Warning,
        }],
    }
}

impl TwoHosts {
    fn queue(&self) -> WorkQueue {
        self.queues_on_a.read(OWNER).unwrap().unwrap().queue
    }

    fn signal_text(&self, key: &str) -> Option<String> {
        self.queue()
            .nodes
            .into_iter()
            .find(|i| i.node_id == ITEM)
            .and_then(|i| i.signals.into_iter().find(|s| s.key == key))
            .map(|s| s.text)
    }
}

#[tokio::test]
async fn a_linked_session_reports_status_to_its_own_item() {
    // Given — the worker runs on the queue's own host
    let hosts = two_hosts();

    // When
    hosts
        .reports_on_a
        .report(&the_item_on_a(), WORKER, &red_phase_done())
        .await
        .unwrap();

    // Then — status, note and badge on the item; the note is in the change log; the owner is told
    assert_eq!(
        hosts.signal_text("report.status").as_deref(),
        Some("red phase done: 6 failing tests")
    );
    assert_eq!(
        hosts.signal_text("report.badge.phase").as_deref(),
        Some("red")
    );
    assert!(hosts
        .queue()
        .changes
        .iter()
        .any(|c| c.after.as_deref() == Some("contract pushed")));
    assert!(hosts
        .queue()
        .changes
        .iter()
        .all(|c| c.source == format!("session-report:{WORKER}")));
    assert!(!hosts.activities_on_a.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_report_from_another_host_returns_after_the_queue_host_has_it() {
    // Given — the worker runs on B
    let hosts = two_hosts();

    // When
    hosts
        .reports_on_b
        .report(&the_item_on_a(), WORKER, &red_phase_done())
        .await
        .unwrap();

    // Then — already on A when the call answers; no delivery pass was run
    assert_eq!(
        hosts.signal_text("report.status").as_deref(),
        Some("red phase done: 6 failing tests")
    );
}

#[tokio::test]
async fn a_report_the_queue_host_cannot_take_fails_naming_the_reason() {
    // Given — A does not answer
    let hosts = two_hosts();
    hosts.route.answering.store(false, Ordering::SeqCst);

    // When
    let failed = hosts
        .reports_on_b
        .report(&the_item_on_a(), WORKER, &red_phase_done())
        .await;

    // Then — the error names the host and the reason; nothing reached A yet
    match failed {
        Err(StateSyncError::Refused(reason)) | Err(StateSyncError::Store(reason)) => {
            assert!(reason.contains(HOST_A), "{reason}");
            assert!(reason.contains("connection refused"), "{reason}");
        }
        other => panic!("expected a failure naming the host, got {other:?}"),
    }
    assert_eq!(hosts.signal_text("report.status"), None);
}
