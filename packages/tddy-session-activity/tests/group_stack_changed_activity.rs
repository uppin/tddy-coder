//! `#pr-groups` 4/5: a group stack change the daemon applied is published to the queue's owner as
//! a recorded, watchable activity that wakes no one, naming the stack and the PRs in and out.

use std::sync::Arc;

use pretty_assertions::assert_eq;
use tddy_session_activity::session_notifications::{
    RecordingSessionNotificationSubscriber, SessionNotificationBus,
};
use tddy_session_activity::work_queue_activity::{
    wakes_owner, Actor, WorkQueueActivities, WorkQueueChange, WorkQueueEvent,
};

fn a_stack_change() -> WorkQueueEvent {
    WorkQueueEvent {
        queue_session_id: "01a20f10-0000-7000-8000-000000000001".to_string(),
        project_id: "proj".to_string(),
        os_user: "dev".to_string(),
        item_id: "g1".to_string(),
        item_title: "#automations".to_string(),
        change: WorkQueueChange::GroupStackChanged {
            stack_number: 1105,
            added: vec![1110],
            removed: vec![1103],
            reordered: false,
            gone: false,
        },
        actor: Actor::StackFollower,
    }
}

#[test]
fn a_followed_stack_change_wakes_no_one() {
    // Given
    let event = a_stack_change();

    // When
    let wakes = wakes_owner(&event);

    // Then
    assert!(!wakes, "a stack change is recorded, not delivered");
}

#[tokio::test]
async fn a_followed_stack_change_is_described_with_the_stack_and_the_prs_in_and_out() {
    // Given
    let recorded = Arc::new(RecordingSessionNotificationSubscriber::new());
    let bus = Arc::new(SessionNotificationBus::new().with_subscriber(Arc::clone(&recorded)));

    // When
    WorkQueueActivities::new(bus)
        .publish(&a_stack_change())
        .await;

    // Then
    let texts: Vec<String> = recorded.received().into_iter().map(|n| n.text).collect();
    assert_eq!(
        texts,
        vec![
            "Work item #automations (g1) followed stack #1105: +#1110 −#1103, by the stack follower"
                .to_string()
        ]
    );
}
