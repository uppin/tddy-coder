//! `#pr-groups` 4/5: a group stack change the daemon applied is published to the queue's owner as
//! a recorded, watchable activity that wakes no one, naming the stack and the PRs in and out.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_daemon_kernel_api::api::session_notification::SessionNotification;
use tddy_daemon_rpc::work_queue::activity::{
    wakes_owner, Actor, WorkQueueActivities, WorkQueueChange, WorkQueueEvent,
};
use tddy_session_activity_api::api::notification_publisher::NotificationPublisher;

/// A publisher that keeps what it is given.
#[derive(Default)]
struct KeptNotifications(Mutex<Vec<SessionNotification>>);

#[async_trait]
impl NotificationPublisher<SessionNotification> for KeptNotifications {
    async fn publish(&self, notification: SessionNotification) {
        self.0.lock().expect("kept").push(notification);
    }
}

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
    let kept = Arc::new(KeptNotifications::default());

    // When
    WorkQueueActivities::new(kept.clone())
        .publish(&a_stack_change())
        .await;

    // Then
    let texts: Vec<String> = kept
        .0
        .lock()
        .expect("kept")
        .iter()
        .map(|n| n.text.clone())
        .collect();
    assert_eq!(
        texts,
        vec![
            "Work item #automations (g1) followed stack #1105: +#1110 −#1103, by the stack follower"
                .to_string()
        ]
    );
}
