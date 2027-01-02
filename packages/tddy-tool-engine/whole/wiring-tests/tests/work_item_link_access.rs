//! What a work-item link (`#workqueue` 6/14) means for access: a session linked to an item is
//! addressed by the queue (`#workqueue` 5/14's rule, extended here).

use pretty_assertions::assert_eq;
use tddy_changeset_api::api::changeset::{WorkItem, WorkQueue};
use tddy_tool_engine_session_tools::work_queue_access::{work_queue_access_of, WorkQueueAccess};

#[test]
fn a_session_linked_to_an_item_is_addressed_by_its_queue() {
    // Given — n1's item was linked to sess-reviewer (the link lives on the item from /green on; the
    // queue here is built the way `link_session` leaves it)
    let mut queue = WorkQueue {
        version: 1,
        nodes: vec![WorkItem {
            node_id: "n1".to_string(),
            ..WorkItem::default()
        }],
        ..Default::default()
    };
    link_through_the_queue_crate(&mut queue, "n1", "sess-reviewer");

    // When
    let access = work_queue_access_of("sess-reviewer", "sess-owner", &queue);

    // Then
    assert_eq!(access, Some(WorkQueueAccess::Addressed));
}

/// Link through the queue crate's own operation, so this test needs no knowledge of where the link is
/// stored.
fn link_through_the_queue_crate(queue: &mut WorkQueue, item_id: &str, session_id: &str) {
    tddy_work_queue_rules::item_links::link_session(
        queue,
        item_id,
        tddy_changeset_format::changeset::LinkedSession {
            session_id: session_id.to_string(),
            daemon_instance_id: String::new(),
        },
    )
    .expect("linked");
}
