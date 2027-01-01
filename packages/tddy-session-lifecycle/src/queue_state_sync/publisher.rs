//! The door's sink: each change of an item's signals, announced on the bus.

use std::sync::{Arc, OnceLock, Weak};

use async_trait::async_trait;
use tddy_daemon_kernel_api::api::session_notification::{
    SessionNotification, SessionNotificationKind, SessionNotificationSource,
};
use tddy_session_activity_api::api::notification_publisher::NotificationPublisher;
use tddy_work_queue_api::api::state_sync::{
    QueueActivity, QueueActivitySink, RouteAnnouncement, RouteAnnouncer, SessionItemRef,
};
use tddy_work_queue_rules::sync_wire::session_of_item_id;

/// The bus the queue's activities are raised on, set once it exists.
///
/// The bus is built with its subscribers, and the recorders the lifecycle subscriber asks for raise
/// onto the bus: the handle is given to them first and [attached](Self::attach) after the bus. It
/// holds the bus weakly, so the bus that owns the subscriber is not kept alive by it.
#[derive(Default)]
pub struct SharedBus(OnceLock<Weak<dyn NotificationPublisher<SessionNotification>>>);

impl SharedBus {
    /// Raise activities onto `bus` from now on. Attaching a second time changes nothing.
    pub fn attach(&self, bus: &Arc<dyn NotificationPublisher<SessionNotification>>) {
        if self.0.set(Arc::downgrade(bus)).is_err() {
            log::warn!("the queue's activity bus is already attached; the second one is ignored");
        }
    }

    fn get(&self) -> Option<Arc<dyn NotificationPublisher<SessionNotification>>> {
        self.0.get().and_then(Weak::upgrade)
    }
}

/// Raises each change as a `work_queue` notification on the queue owner's session: attention
/// required when the change wakes the owner, activity otherwise — the same conventions as the
/// queue's other changes (`tddy-daemon-rpc`'s `WorkQueueActivities`).
pub struct QueueActivityPublisher {
    bus: Arc<SharedBus>,
    /// The OS user whose sessions hold the queue, and so the owner of the notification.
    os_user: String,
}

impl QueueActivityPublisher {
    pub fn new(bus: Arc<SharedBus>, os_user: impl Into<String>) -> Self {
        Self {
            bus,
            os_user: os_user.into(),
        }
    }

    fn notification_of(&self, activity: QueueActivity) -> SessionNotification {
        let kind = if activity.wakes_the_owner {
            SessionNotificationKind::AttentionRequired
        } else {
            SessionNotificationKind::Activity
        };
        SessionNotification {
            label: activity.queue_owner_session_id.clone(),
            session_id: activity.queue_owner_session_id,
            os_user: self.os_user.clone(),
            kind,
            source: SessionNotificationSource::WorkQueue,
            text: activity.text,
            agent: None,
            question: None,
            ended: None,
            activity_status: None,
            message: None,
            activity: None,
            at_unix_ms: activity.change.at_unix_ms,
            captured: None,
            passphrase: None,
        }
    }
}

#[async_trait]
impl QueueActivitySink for QueueActivityPublisher {
    async fn announce(&self, activity: QueueActivity) {
        let Some(bus) = self.bus.get() else {
            log::warn!(
                "no session notification bus to announce on; a change of the queue of session {} \
                 is recorded but not announced",
                activity.queue_owner_session_id
            );
            return;
        };
        bus.publish(self.notification_of(activity)).await;
    }
}

/// Tells the operator that the route to a queue's host is failing, and that it recovered
/// (`#queue-truth` 4/12): one notification per session whose item state is waiting, raised on that
/// session — the queue's own session is on the other host, where this daemon has no record of it.
pub struct RouteNoticePublisher {
    bus: Arc<SharedBus>,
    /// The OS user whose sessions wait, and so the owner of the notifications.
    os_user: String,
}

impl RouteNoticePublisher {
    pub fn new(bus: Arc<SharedBus>, os_user: impl Into<String>) -> Self {
        Self {
            bus,
            os_user: os_user.into(),
        }
    }

    fn notification_for(
        &self,
        session_id: String,
        announcement: &RouteAnnouncement,
    ) -> SessionNotification {
        let (kind, text, at_unix_ms) = match announcement {
            RouteAnnouncement::Failing {
                queue_daemon_instance_id,
                since_unix_ms,
                reason,
            } => (
                SessionNotificationKind::AttentionRequired,
                format!(
                    "its work queue's host {queue_daemon_instance_id} has not taken its state \
                     since {since_unix_ms}: {reason}. The state is kept and retried."
                ),
                *since_unix_ms,
            ),
            RouteAnnouncement::Recovered {
                queue_daemon_instance_id,
            } => (
                SessionNotificationKind::Activity,
                format!("its work queue's host {queue_daemon_instance_id} takes its state again"),
                tddy_daemon_kernel_api::api::now_unix_ms(),
            ),
        };
        SessionNotification {
            label: session_id.clone(),
            session_id,
            os_user: self.os_user.clone(),
            kind,
            source: SessionNotificationSource::WorkQueue,
            text,
            agent: None,
            question: None,
            ended: None,
            activity_status: None,
            message: None,
            activity: None,
            at_unix_ms,
            captured: None,
            passphrase: None,
        }
    }
}

/// The local sessions `waiting` items are worked by: an item named by its session is that
/// session's; any other is the queue owner's.
fn sessions_of(waiting: &[SessionItemRef]) -> std::collections::BTreeSet<String> {
    waiting
        .iter()
        .map(|item| {
            session_of_item_id(&item.item_id)
                .unwrap_or(&item.queue_owner_session_id)
                .to_string()
        })
        .collect()
}

#[async_trait]
impl RouteAnnouncer for RouteNoticePublisher {
    async fn announce(&self, announcement: RouteAnnouncement) {
        self.announce_waiting(announcement, Vec::new()).await;
    }

    async fn announce_waiting(
        &self,
        announcement: RouteAnnouncement,
        waiting: Vec<SessionItemRef>,
    ) {
        let sessions = sessions_of(&waiting);
        let Some(bus) = self.bus.get().filter(|_| !sessions.is_empty()) else {
            log::error!("a work queue's host is not taking item state: {announcement:?}");
            return;
        };
        for session_id in sessions {
            bus.publish(self.notification_for(session_id, &announcement))
                .await;
        }
    }
}
