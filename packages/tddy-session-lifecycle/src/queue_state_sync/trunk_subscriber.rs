//! The bus subscriber that reads a queue's trunk again when a commit lands on it (`#queue-truth`
//! 12/12).

use std::sync::Arc;

use async_trait::async_trait;
use tddy_daemon_kernel_api::api::session_notification::{
    SessionNotification, SessionNotificationSource,
};
use tddy_session_activity_api::api::notification_subscriber::SessionNotificationSubscriber;
use tddy_work_queue_api::api::state_sync::TrunkRefresh;

/// Feeds each trunk commit an orchestrator is told of to the [`TrunkRefresh`] of its OS user: the
/// notification's session is the queue's owner, so its queue's trunk is read again. An owner with
/// no queue here changes nothing.
pub struct QueueTrunkSubscriber {
    refresh: Arc<dyn TrunkRefresh>,
}

impl QueueTrunkSubscriber {
    pub fn new(refresh: Arc<dyn TrunkRefresh>) -> Self {
        Self { refresh }
    }
}

#[async_trait]
impl SessionNotificationSubscriber for QueueTrunkSubscriber {
    fn name(&self) -> &'static str {
        "queue-trunk"
    }

    fn wants(&self, notification: &SessionNotification) -> bool {
        notification.source == SessionNotificationSource::TrunkCommit
    }

    async fn deliver(&self, notification: &SessionNotification) -> anyhow::Result<()> {
        self.refresh
            .refresh_trunk(&notification.os_user, &notification.session_id)
            .await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use tddy_daemon_kernel_api::api::session_notification::SessionNotificationKind;

    #[derive(Default)]
    struct Refreshed(Mutex<Vec<(String, String)>>);

    #[async_trait]
    impl TrunkRefresh for Refreshed {
        async fn refresh_trunk(&self, os_user: &str, queue_owner_session_id: &str) {
            self.0
                .lock()
                .unwrap()
                .push((os_user.to_string(), queue_owner_session_id.to_string()));
        }
    }

    fn a_notification(source: SessionNotificationSource) -> SessionNotification {
        SessionNotification {
            session_id: "orchestrator".to_string(),
            os_user: "dev".to_string(),
            label: String::new(),
            kind: SessionNotificationKind::Activity,
            source,
            text: "master abc123 a commit".to_string(),
            agent: None,
            question: None,
            ended: None,
            captured: None,
            activity_status: None,
            message: None,
            activity: None,
            passphrase: None,
            at_unix_ms: 1,
        }
    }

    #[tokio::test]
    async fn a_trunk_commit_reads_the_owners_queue_trunk_and_nothing_else_does() {
        // Given
        let refreshed = Arc::new(Refreshed::default());
        let subscriber = QueueTrunkSubscriber::new(refreshed.clone());
        let commit = a_notification(SessionNotificationSource::TrunkCommit);
        let other = a_notification(SessionNotificationSource::WorkQueue);

        // When
        let wanted = (subscriber.wants(&commit), subscriber.wants(&other));
        subscriber.deliver(&commit).await.unwrap();

        // Then
        assert_eq!(wanted, (true, false));
        assert_eq!(
            *refreshed.0.lock().unwrap(),
            vec![("dev".to_string(), "orchestrator".to_string())]
        );
    }
}
