//! `#queue-truth` 4/12: a session on another host names its item by the session that works it, and
//! the queue's host finds the node.
//!
//! Host B holds the session `child` and records its lifecycle through the routing door; host A holds
//! the queue of `orchestrator`, whose node `n4` is linked to `child`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_changeset_api::api::changeset::WorkItem;
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_fs_contract::Fs;
use tddy_fs_testing::mem_fs;
use tddy_work_queue::api::state_sync::{
    QueueActivity, QueueActivitySink, QueueHostRoute, QueueStateSync, RemoteItemSignals,
    RouteAnnouncement, RouteAnnouncer, RouteError, RoutedItemRef, RoutedItemResolver,
    SessionItemRef, SessionLifecycleRecorder, StateSyncError,
};
use tddy_work_queue::state_sync::{
    RemoteSignalsService, RoutedLifecycleSync, RoutedStateSync, SessionKeyedDoor, StoreStateSync,
    SyncOutbox,
};
use tddy_work_queue_rules::item_signals::{lifecycle_signal, SessionLifecycle, SignalWrite};
use tddy_work_queue_rules::sync_wire::{
    decode_ack, decode_call, encode_ack, encode_call, item_id_of_session, ItemSignalsAck,
};

const HOST_A: &str = "host-a";
const OWNER: &str = "orchestrator";
const CHILD: &str = "child";

struct Quiet;

#[async_trait]
impl QueueActivitySink for Quiet {
    async fn announce(&self, _activity: QueueActivity) {}
}

#[async_trait]
impl RouteAnnouncer for Quiet {
    async fn announce(&self, _announcement: RouteAnnouncement) {}
}

/// The direct call from B to A, as the daemons make it: the batch is encoded as the call, decoded
/// on A, applied through A's door, and answered with the typed acknowledgement. The test can cut it.
struct ToHostA {
    service: RemoteSignalsService,
    answering: Arc<AtomicBool>,
}

#[async_trait]
impl QueueHostRoute for ToHostA {
    async fn deliver(&self, _host: &str, batch: &RemoteItemSignals) -> Result<(), RouteError> {
        if !self.answering.load(Ordering::SeqCst) {
            return Err(RouteError("host-a: connection refused".to_string()));
        }
        let sent = encode_call(&batch.to_call("ada")).map_err(RouteError)?;
        let received = RemoteItemSignals::from_call(decode_call(&sent).map_err(RouteError)?);
        let changes = self
            .service
            .apply(&received)
            .await
            .map_err(|e| RouteError(e.to_string()))?;
        let answer = encode_ack(&ItemSignalsAck {
            applied: changes.len(),
        })
        .map_err(RouteError)?;
        decode_ack(&answer).map(drop).map_err(RouteError)
    }
}

struct ChildOnHostA;

impl RoutedItemResolver for ChildOnHostA {
    fn routed_item_of(&self, session_id: &str) -> Option<RoutedItemRef> {
        (session_id == CHILD).then(|| RoutedItemRef {
            item: SessionItemRef {
                queue_owner_session_id: OWNER.to_string(),
                item_id: item_id_of_session(session_id),
            },
            queue_daemon_instance_id: HOST_A.to_string(),
        })
    }
}

/// Host A's disk, with the queue of `OWNER` on it.
struct HostA {
    disk: Arc<dyn Fs>,
}

impl HostA {
    fn holding(items: &[(&str, Option<&str>)]) -> Self {
        let host = Self { disk: mem_fs() };
        let queues = host.queues();
        queues.create_for_session(OWNER, "project-1", 1).unwrap();
        queues
            .update(OWNER, |queue| {
                for (id, session) in items {
                    queue.nodes.push(WorkItem {
                        node_id: id.to_string(),
                        session_id: session.map(str::to_string),
                        ..Default::default()
                    });
                }
            })
            .unwrap();
        host
    }

    fn queues(&self) -> SessionWorkQueues {
        SessionWorkQueues::with_fs("/data-a/sessions", self.disk.clone())
    }

    fn door(&self) -> Arc<dyn QueueStateSync> {
        let store = Arc::new(StoreStateSync::new(
            self.queues(),
            Arc::new(Quiet),
            Arc::new(|| 1_798_800_000_000),
        ));
        Arc::new(SessionKeyedDoor::new(self.queues(), store))
    }

    fn lifecycle_of(&self, item_id: &str) -> Option<String> {
        self.queues()
            .read(OWNER)
            .unwrap()
            .unwrap()
            .queue
            .nodes
            .into_iter()
            .find(|item| item.node_id == item_id)?
            .signals
            .into_iter()
            .find(|signal| signal.key == "session.lifecycle")
            .map(|signal| signal.text)
    }
}

/// Host B: the session's recorder, and the routing door its outbox is delivered through.
fn host_b(a: &HostA) -> (RoutedLifecycleSync, Arc<RoutedStateSync>, Arc<AtomicBool>) {
    let answering = Arc::new(AtomicBool::new(true));
    let disk = mem_fs();
    let local = Arc::new(StoreStateSync::new(
        SessionWorkQueues::with_fs("/data-b/sessions", disk.clone()),
        Arc::new(Quiet),
        Arc::new(|| 1_798_800_000_000),
    ));
    let routed = Arc::new(RoutedStateSync::new(
        local,
        Arc::new(ToHostA {
            service: RemoteSignalsService::new(a.door()),
            answering: Arc::clone(&answering),
        }),
        SyncOutbox::open(disk, "/data-b/queue-sync-outbox.json").unwrap(),
        Arc::new(Quiet),
        "host-b",
        Arc::new(|| 1_798_800_000_000),
    ));
    (
        RoutedLifecycleSync::new(Arc::clone(&routed), Arc::new(ChildOnHostA)),
        routed,
        answering,
    )
}

fn running(item: &SessionItemRef) -> (SessionItemRef, Vec<SignalWrite>) {
    (
        item.clone(),
        vec![lifecycle_signal(&SessionLifecycle::Running)],
    )
}

fn the_item_named_by_its_session() -> SessionItemRef {
    SessionItemRef {
        queue_owner_session_id: OWNER.to_string(),
        item_id: item_id_of_session(CHILD),
    }
}

#[tokio::test]
async fn a_session_on_another_host_is_recorded_on_the_node_linked_to_it() {
    // Given — A's queue has two nodes, and only n4 is worked by `child`
    let a = HostA::holding(&[("n3", Some("someone-else")), ("n4", Some(CHILD))]);
    let (recorder, routed, _answering) = host_b(&a);

    // When — the session waits on a permission prompt, and B delivers
    recorder
        .on_lifecycle(CHILD, &SessionLifecycle::WaitingOnPermission)
        .await
        .unwrap();
    routed.deliver_pending().await.unwrap();

    // Then
    assert_eq!(
        a.lifecycle_of("n4").as_deref(),
        Some("waiting on a permission prompt")
    );
    assert_eq!(a.lifecycle_of("n3"), None);
}

#[tokio::test]
async fn a_dropped_peer_is_retried_from_the_outbox_until_it_answers() {
    // Given — A does not answer, and the session on B waits on a question
    let a = HostA::holding(&[("n4", Some(CHILD))]);
    let (recorder, routed, answering) = host_b(&a);
    answering.store(false, Ordering::SeqCst);
    recorder
        .on_lifecycle(CHILD, &SessionLifecycle::WaitingOnQuestion)
        .await
        .unwrap();

    // When — B tries twice while A is down, then A answers
    routed.deliver_pending().await.unwrap();
    routed.deliver_pending().await.unwrap();
    let while_down = (a.lifecycle_of("n4"), routed.has_pending());
    answering.store(true, Ordering::SeqCst);
    routed.deliver_pending().await.unwrap();

    // Then — nothing arrived and the write stayed; afterwards it arrived and was forgotten
    assert_eq!(while_down, (None, Ok(true)));
    assert_eq!(
        a.lifecycle_of("n4").as_deref(),
        Some("waiting on a question")
    );
    assert_eq!(routed.has_pending(), Ok(false));
}

#[tokio::test]
async fn a_session_no_node_of_the_queue_is_linked_to_is_refused_and_kept_waiting() {
    // Given — A's queue has no node worked by `child`
    let a = HostA::holding(&[("n3", Some("someone-else"))]);
    let (recorder, routed, _answering) = host_b(&a);
    recorder
        .on_lifecycle(CHILD, &SessionLifecycle::Running)
        .await
        .unwrap();

    // When
    routed.deliver_pending().await.unwrap();

    // Then — nothing was written to the wrong node, and the write is not dropped
    assert_eq!(a.lifecycle_of("n3"), None);
    assert_eq!(routed.has_pending(), Ok(true));
}

#[tokio::test]
async fn a_session_of_no_item_is_recorded_nowhere() {
    // Given
    let a = HostA::holding(&[("n4", Some(CHILD))]);
    let (recorder, routed, _answering) = host_b(&a);

    // When
    recorder
        .on_lifecycle("a-session-of-no-item", &SessionLifecycle::Running)
        .await
        .unwrap();

    // Then — nothing waits for delivery
    assert_eq!(routed.has_pending(), Ok(false));
}

#[tokio::test]
async fn an_item_named_by_its_session_is_found_in_the_queue() {
    // Given
    let a = HostA::holding(&[("n3", Some("someone-else")), ("n4", Some(CHILD))]);
    let (item, writes) = running(&the_item_named_by_its_session());

    // When
    let changes = a
        .door()
        .apply(&item, &writes, "session-lifecycle")
        .await
        .unwrap();

    // Then
    assert_eq!(changes.len(), 1);
    assert_eq!(a.lifecycle_of("n4").as_deref(), Some("running"));
    assert_eq!(a.lifecycle_of("n3"), None);
}

#[tokio::test]
async fn a_session_no_node_is_linked_to_is_refused_not_guessed() {
    // Given
    let a = HostA::holding(&[("n3", None)]);
    let (item, writes) = running(&the_item_named_by_its_session());

    // When
    let refused = a.door().apply(&item, &writes, "session-lifecycle").await;

    // Then
    assert!(
        matches!(refused, Err(StateSyncError::Refused(_))),
        "{refused:?}"
    );
    assert_eq!(a.lifecycle_of("n3"), None);
}

#[tokio::test]
async fn an_item_named_by_its_id_passes_through_unchanged() {
    // Given
    let a = HostA::holding(&[("n3", None)]);
    let item = SessionItemRef {
        queue_owner_session_id: OWNER.to_string(),
        item_id: "n3".to_string(),
    };
    let writes = [lifecycle_signal(&SessionLifecycle::IdleAfterTurn)];

    // When
    a.door()
        .apply(&item, &writes, "session-lifecycle")
        .await
        .unwrap();

    // Then
    assert_eq!(a.lifecycle_of("n3").as_deref(), Some("idle after its turn"));
}
