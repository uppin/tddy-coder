//! Moving, landing or propagating a work item tells the queue's owner (`#workqueue` 8/14, 14/14). A
//! change — a reorder or a change of parents, a landing, a propagation, a refusal, a schedule firing; by
//! the user, by an agent or by an armed schedule — is published as an activity of the queue's **owning
//! session**, of the session-own source `WorkQueue` (watch kind `work_queue`). The owner's agent can
//! wait for it; a change its own agent made is recorded but does not wake it.
//!
//! One kind with a change enum: every queue event is a [`WorkQueueChange`] variant, not a watch kind.

use std::sync::Arc;

use tddy_daemon_kernel_api::api::session_notification::{
    SessionNotification, SessionNotificationKind, SessionNotificationSource,
};
use tddy_session_activity_api::api::notification_publisher::NotificationPublisher;

/// What changed about one item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkQueueChange {
    /// Moved in the reading order, 0-based positions.
    Reordered { from: u32, to: u32 },
    /// Its parents (planned bases) changed.
    ParentsChanged {
        before: Vec<String>,
        after: Vec<String>,
    },
    /// Its pull request was merged (`#workqueue` 14/14), as `sha`.
    Landed { sha: String },
    /// Its branch was rebased onto `onto` and pushed (`#workqueue` 14/14).
    Propagated { onto: String },
    /// A land or a propagation of it was refused (`#workqueue` 14/14): `action` is `land` or
    /// `propagate`, `reason` names what is in the way.
    Refused { action: String, reason: String },
    /// An armed schedule of it fired (`#workqueue` 14/14): `action` is `merge` or `propagate`.
    ScheduleFired { action: String },
    /// `#pr-groups` 4/5: the group's registered stack changed on GitHub, and the change was applied
    /// — `added` and `removed` are PR numbers; `gone` says the stack is no longer registered.
    GroupStackChanged {
        stack_number: u64,
        added: Vec<u64>,
        removed: Vec<u64>,
        reordered: bool,
        gone: bool,
    },
}

/// Who changed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Actor {
    /// The operator, in the browser.
    User { login: String },
    /// A session's agent, through a tool.
    Agent { session_id: String },
    /// The daemon, firing a schedule `armed_by` armed (`#workqueue` 14/14).
    Schedule { armed_by: String },
    /// `#pr-groups` 4/5: the daemon, following a group's GitHub stack. Its changes are recorded and
    /// watchable, and wake no one — like PR events.
    StackFollower,
}

/// One change of one item of a session's queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkQueueEvent {
    pub queue_session_id: String,
    pub project_id: String,
    pub os_user: String,
    pub item_id: String,
    pub item_title: String,
    pub change: WorkQueueChange,
    pub actor: Actor,
}

/// The sink this host's session notifications are raised onto.
pub(crate) type SessionPublisher = Arc<dyn NotificationPublisher<SessionNotification>>;

/// Publishes queue changes as activities of the owning session.
pub struct WorkQueueActivities {
    bus: Arc<dyn NotificationPublisher<SessionNotification>>,
}

impl WorkQueueActivities {
    pub fn new(bus: Arc<dyn NotificationPublisher<SessionNotification>>) -> Self {
        Self { bus }
    }

    /// Publish `event` as an activity of `event.queue_session_id`.
    ///
    /// Its kind carries [`wakes_owner`]: `AttentionRequired` for a change anyone but the owner's own
    /// agent made, `Activity` — recorded, never delivered — for one its own agent made.
    pub async fn publish(&self, event: &WorkQueueEvent) {
        let kind = if wakes_owner(event) {
            SessionNotificationKind::AttentionRequired
        } else {
            SessionNotificationKind::Activity
        };
        let notification = SessionNotification {
            session_id: event.queue_session_id.clone(),
            os_user: event.os_user.clone(),
            label: event.queue_session_id.clone(),
            kind,
            source: SessionNotificationSource::WorkQueue,
            text: describe(event),
            agent: None,
            question: None,
            ended: None,
            activity_status: None,
            message: None,
            activity: None,
            at_unix_ms: tddy_daemon_kernel_api::api::now_unix_ms(),
            captured: None,
            passphrase: None,
        };
        self.bus.publish(notification).await;
    }
}

/// Whether `event` wakes its queue's owner: every change except one its own agent made and one the
/// stack follower made — a followed stack's change is recorded and watchable, never delivered.
pub fn wakes_owner(event: &WorkQueueEvent) -> bool {
    !matches!(
        &event.actor,
        Actor::Agent { session_id } if session_id == &event.queue_session_id
    ) && !matches!(&event.actor, Actor::StackFollower)
}

/// The one line a change is announced as, positions 1-based as the queue's view shows them.
fn describe(event: &WorkQueueEvent) -> String {
    let actor = match &event.actor {
        Actor::User { login } => login.clone(),
        Actor::Agent { session_id } => format!("session {session_id}"),
        Actor::Schedule { armed_by } => format!("a schedule {armed_by} armed"),
        Actor::StackFollower => "the stack follower".to_string(),
    };
    let change = match &event.change {
        WorkQueueChange::Reordered { from, to } => {
            format!("moved from position {} to {}", from + 1, to + 1)
        }
        WorkQueueChange::ParentsChanged { before, after } => format!(
            "parents changed from [{}] to [{}]",
            before.join(", "),
            after.join(", ")
        ),
        WorkQueueChange::Landed { sha } => format!("landed as {sha}"),
        WorkQueueChange::Propagated { onto } => format!("propagated onto {onto}"),
        WorkQueueChange::Refused { action, reason } => format!("{action} was refused: {reason}"),
        WorkQueueChange::ScheduleFired { action } => format!("had its armed {action} fire"),
        WorkQueueChange::GroupStackChanged {
            stack_number,
            added,
            removed,
            reordered,
            gone,
        } => {
            let mut parts: Vec<String> = added.iter().map(|n| format!("+#{n}")).collect();
            parts.extend(removed.iter().map(|n| format!("\u{2212}#{n}")));
            if *reordered {
                parts.push("reordered".to_string());
            }
            if *gone {
                parts.push("gone".to_string());
            }
            format!(
                "followed stack #{stack_number}: {}",
                if parts.is_empty() {
                    "unchanged".to_string()
                } else {
                    parts.join(" ")
                }
            )
        }
    };
    format!(
        "Work item {} ({}) {change}, by {actor}",
        event.item_title, event.item_id
    )
}

/// The publisher the work queue's unit tests read what was raised from.
#[cfg(test)]
pub(crate) mod test_publisher {
    use std::sync::Mutex;

    use super::{NotificationPublisher, SessionNotification};

    #[derive(Default)]
    pub(crate) struct RecordingPublisher(Mutex<Vec<SessionNotification>>);

    impl RecordingPublisher {
        /// Every notification raised so far, in order.
        pub(crate) fn received(&self) -> Vec<SessionNotification> {
            self.0.lock().expect("the recorded notifications").clone()
        }
    }

    #[async_trait::async_trait]
    impl NotificationPublisher<SessionNotification> for RecordingPublisher {
        async fn publish(&self, notification: SessionNotification) {
            self.0
                .lock()
                .expect("the recorded notifications")
                .push(notification);
        }
    }
}
