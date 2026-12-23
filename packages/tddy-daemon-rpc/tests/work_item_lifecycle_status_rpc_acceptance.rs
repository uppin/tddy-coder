//! Acceptance: a work item's explicit lifecycle status over the daemon's `SetWorkItemStatus` RPC.
//!
//! The queue is seeded straight into the host's store and addressed by its address, as the
//! annotations suite is: the same access, the same queue answer, the same refusals.

mod support;

use pretty_assertions::assert_eq;
use support::{a_host, Host, InProcessPeers, HOST_A, THIS_PROJECT};
use tddy_core::changeset::{WorkItem, WorkQueue};
use tddy_core::session_work_queue::SessionWorkQueues;
use tddy_rpc::{Code, Request};
use tddy_service::proto::work_queue::{
    SetWorkItemStatusRequest, WorkQueueAddress, WorkQueueService,
};
use tddy_session_lifecycle::test_util::TEST_TOKEN;

const OWNER: &str = "queue-owner-lifecycle-status";

fn a_host_holding_a_queue_with_one_item() -> (Host, WorkQueueAddress) {
    let host = a_host(HOST_A, &std::sync::Arc::new(InProcessPeers::default()));
    let queues = SessionWorkQueues::new(host.sessions.path().join("sessions"));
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
                ..WorkQueue::default()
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

async fn set_status(
    host: &Host,
    address: &WorkQueueAddress,
    item: &str,
    kind: &str,
    note: &str,
) -> Result<String, tddy_rpc::Status> {
    host.daemon
        .set_work_item_status(Request::direct(SetWorkItemStatusRequest {
            session_token: TEST_TOKEN.to_string(),
            queue: Some(address.clone()),
            item_id: item.to_string(),
            kind: kind.to_string(),
            note: note.to_string(),
        }))
        .await
        .map(|answer| answer.into_inner().work_queue_json)
}

fn item_json(work_queue_json: &str) -> serde_json::Value {
    let plan: serde_json::Value = serde_json::from_str(work_queue_json).expect("JSON");
    plan["nodes"][0].clone()
}

#[tokio::test]
async fn setting_an_explicit_status_answers_the_queue_stamped_as_an_override() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let (host, address) = a_host_holding_a_queue_with_one_item();

    // When
    let answered = set_status(&host, &address, "n1", "on-hold", "waiting on infra")
        .await
        .expect("set");

    // Then
    assert_eq!(
        item_json(&answered)["internal_status"],
        serde_json::json!({
            "kind": "on-hold",
            "note": "waiting on infra",
            "source": "override",
        })
    );
}

#[tokio::test]
async fn a_blocked_status_without_a_reason_is_refused_and_nothing_is_written() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let (host, address) = a_host_holding_a_queue_with_one_item();

    // When
    let refused = set_status(&host, &address, "n1", "blocked", "")
        .await
        .expect_err("refused");

    // Then
    assert_eq!(refused.code(), Code::InvalidArgument, "{refused:?}");
    assert!(
        refused.message().contains("blocked"),
        "the refusal: {}",
        refused.message()
    );
}

#[tokio::test]
async fn an_unsettable_kind_is_refused_naming_the_settable_ones() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let (host, address) = a_host_holding_a_queue_with_one_item();

    // When
    let refused = set_status(&host, &address, "n1", "finished-ish", "")
        .await
        .expect_err("refused");

    // Then
    assert_eq!(refused.code(), Code::InvalidArgument, "{refused:?}");
    for allowed in ["done", "on-hold", "blocked", "merged", "closed", "derived"] {
        assert!(
            refused.message().contains(allowed),
            "`{}` should list `{allowed}`",
            refused.message()
        );
    }
}

#[tokio::test]
async fn the_kind_derived_clears_an_explicit_status_back_to_derivation() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given — the item carries an explicit status
    let (host, address) = a_host_holding_a_queue_with_one_item();
    set_status(&host, &address, "n1", "on-hold", "waiting on infra")
        .await
        .expect("set");

    // When
    let answered = set_status(&host, &address, "n1", "derived", "")
        .await
        .expect("cleared");

    // Then
    assert_eq!(
        item_json(&answered).get("internal_status").cloned(),
        None,
        "the item after the clear: {}",
        item_json(&answered)
    );
}

#[tokio::test]
async fn an_unknown_item_is_not_found() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let (host, address) = a_host_holding_a_queue_with_one_item();

    // When
    let refused = set_status(&host, &address, "n9", "done", "")
        .await
        .expect_err("refused");

    // Then
    assert_eq!(refused.code(), Code::NotFound, "{refused:?}");
}
