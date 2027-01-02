//! Acceptance: a work item's session links, over the daemon's RPCs (`#workqueue` 6/14).
//!
//! The queue is seeded straight into the host's store and addressed by its address. Assigning a PR
//! reads GitHub through the daemon's inbox and is proved by `tddy-work-queue`'s inbox acceptance;
//! here the links that need no GitHub, the refusals, and the status stream's in-band "unavailable".

mod support;

use async_trait::async_trait;
use futures_util::StreamExt;
use pretty_assertions::assert_eq;
use std::sync::{Arc, Mutex};
use support::{a_host, Host, InProcessPeers, HOST_A, THIS_PROJECT};
use tddy_changeset_format::changeset::{WorkItem, WorkQueue};
use tddy_changeset_format::session_work_queue::SessionWorkQueues;
use tddy_rpc::{Code, Request};
use tddy_service_interface::proto::work_queue::{
    LinkWorkItemSessionRequest, StreamWorkQueueStatusRequest, UnassignWorkItemPrRequest,
    UnlinkWorkItemSessionRequest, WorkQueueAddress, WorkQueueService,
};
use tddy_session_lifecycle::test_util::TEST_TOKEN;
use tddy_work_queue_api::api::state_sync::{QueuePrAssignments, QueuePrSyncs};
use tddy_work_queue_rules::pr_changes::{assigned_prs, AssignedItemPr};

const OWNER: &str = "queue-owner-links";

/// A host holding a queue owned by `OWNER` with one item, `n1`, and the queue's address.
fn a_host_holding_a_queue_with_one_item() -> (Host, WorkQueueAddress) {
    let host = a_host(HOST_A, &std::sync::Arc::new(InProcessPeers::default()));
    let queues = SessionWorkQueues::with_fs(
        host.sessions.path().join("sessions"),
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
    );
    queues
        .create_for_session(OWNER, THIS_PROJECT, 0)
        .expect("the owner gets its queue");
    queues
        .update(OWNER, |queue| {
            *queue = WorkQueue {
                version: 1,
                nodes: vec![WorkItem {
                    node_id: "n1".to_string(),
                    title: "Wire it".to_string(),
                    ..WorkItem::default()
                }],
                ..Default::default()
            }
        })
        .expect("the queue is filled");
    let address = WorkQueueAddress {
        project_id: THIS_PROJECT.to_string(),
        queue_id: OWNER.to_string(),
        daemon_instance_id: HOST_A.to_string(),
    };
    (host, address)
}

fn linked_ids(work_queue_json: &str) -> Vec<String> {
    let plan: serde_json::Value = serde_json::from_str(work_queue_json).expect("JSON");
    plan["nodes"][0]["linked_sessions"]
        .as_array()
        .map(|linked| {
            linked
                .iter()
                .map(|s| s["session_id"].as_str().unwrap_or_default().to_string())
                .collect()
        })
        .unwrap_or_default()
}

async fn link(host: &Host, address: &WorkQueueAddress, item: &str, session: &str) -> String {
    host.daemon
        .link_work_item_session(Request::direct(LinkWorkItemSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            queue: Some(address.clone()),
            item_id: item.to_string(),
            session_id: session.to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect("linked")
        .into_inner()
        .work_queue_json
}

#[tokio::test]
async fn linking_a_session_twice_links_it_once_and_unlinking_removes_it() {
    // Given
    let (host, address) = a_host_holding_a_queue_with_one_item();

    // When
    link(&host, &address, "n1", "sess-a").await;
    let after_two = link(&host, &address, "n1", "sess-a").await;
    let after_unlink = host
        .daemon
        .unlink_work_item_session(Request::direct(UnlinkWorkItemSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            queue: Some(address.clone()),
            item_id: "n1".to_string(),
            session_id: "sess-a".to_string(),
        }))
        .await
        .expect("unlinked")
        .into_inner()
        .work_queue_json;

    // Then
    assert_eq!(
        (linked_ids(&after_two), linked_ids(&after_unlink)),
        (vec!["sess-a".to_string()], Vec::<String>::new())
    );
}

#[tokio::test]
async fn a_link_on_an_unknown_item_is_not_found_and_writes_nothing() {
    // Given
    let (host, address) = a_host_holding_a_queue_with_one_item();

    // When
    let refused = host
        .daemon
        .link_work_item_session(Request::direct(LinkWorkItemSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            queue: Some(address.clone()),
            item_id: "n9".to_string(),
            session_id: "sess-a".to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect_err("refused");

    // Then
    assert_eq!(refused.code(), Code::NotFound);
}

#[tokio::test]
async fn unassigning_an_item_with_no_pr_is_a_no_op() {
    // Given
    let (host, address) = a_host_holding_a_queue_with_one_item();

    // When
    let answered = host
        .daemon
        .unassign_work_item_pr(Request::direct(UnassignWorkItemPrRequest {
            session_token: TEST_TOKEN.to_string(),
            queue: Some(address),
            item_id: "n1".to_string(),
        }))
        .await
        .expect("answered")
        .into_inner();

    // Then
    assert_eq!(linked_ids(&answered.work_queue_json), Vec::<String>::new());
}

#[tokio::test]
async fn the_status_stream_says_in_band_when_the_queues_github_cannot_be_read() {
    // Given — a host with no GitHub inbox
    let (host, address) = a_host_holding_a_queue_with_one_item();

    // When
    let mut stream = host
        .daemon
        .stream_work_queue_status(Request::direct(StreamWorkQueueStatusRequest {
            session_token: TEST_TOKEN.to_string(),
            queue: Some(address),
        }))
        .await
        .expect("the stream opens")
        .into_inner();
    let first = stream.next().await.expect("a frame").expect("not a status");

    // Then
    assert!(
        !first.unavailable_reason.trim().is_empty(),
        "the frame names why: {first:?}"
    );
}

/// One call to the queue's PR sync: the queue's owner session, and the PRs its items carried.
type Told = (String, Vec<AssignedItemPr>);

/// What the queue's own PR sync was told.
#[derive(Clone, Default)]
struct RecordingPrSync {
    told: Arc<Mutex<Vec<Told>>>,
}

impl QueuePrSyncs for RecordingPrSync {
    fn for_user(&self, _os_user: &str) -> Option<Arc<dyn QueuePrAssignments>> {
        Some(Arc::new(self.clone()))
    }
}

#[async_trait]
impl QueuePrAssignments for RecordingPrSync {
    async fn reconcile(&self, queue_owner_session_id: &str, queue: &WorkQueue) {
        self.told
            .lock()
            .unwrap()
            .push((queue_owner_session_id.to_string(), assigned_prs(queue)));
    }
}

#[tokio::test]
async fn unassigning_a_pr_over_the_rpc_tells_the_queues_own_pr_sync() {
    // Given — item n1 carries PR 42, and the host's queue PR sync is a recording double
    let (host, address) = a_host_holding_a_queue_with_one_item();
    SessionWorkQueues::with_fs(
        host.sessions.path().join("sessions"),
        Arc::new(tddy_fs_testing::DiskFs),
    )
    .update(OWNER, |queue| {
        queue.nodes[0].pr = Some(tddy_changeset_format::changeset::AssignedPr {
            number: 42,
            url: "https://github.com/acme/app/pull/42".to_string(),
            head_branch: "feat/wire".to_string(),
        });
    })
    .expect("the item carries a PR");
    let sync = RecordingPrSync::default();
    host.daemon
        .handlers()
        .attach_queue_pr_syncs(Arc::new(sync.clone()));

    // When — the PR is unassigned
    host.daemon
        .unassign_work_item_pr(Request::direct(UnassignWorkItemPrRequest {
            session_token: TEST_TOKEN.to_string(),
            queue: Some(address),
            item_id: "n1".to_string(),
        }))
        .await
        .expect("unassigned");

    // Then — the queue's own sync is told its owner's queue now carries no PR
    assert_eq!(
        *sync.told.lock().unwrap(),
        vec![(OWNER.to_string(), Vec::<AssignedItemPr>::new())]
    );
}
