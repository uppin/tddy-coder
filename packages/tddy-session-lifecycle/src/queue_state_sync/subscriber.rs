//! The bus subscriber that records a session's lifecycle on its work item.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tddy_daemon_kernel_api::api::session_notification::SessionNotification;
use tddy_session_activity_api::api::notification_subscriber::SessionNotificationSubscriber;
use tddy_work_queue_api::api::state_sync::SessionLifecycleRecorder;

use super::lifecycle_of;

/// What records the lifecycles of one OS user's sessions, or `None` when that user has no queues
/// on this host. The composition root builds it: the recorder is the queue's door and resolver
/// over the user's sessions directory.
pub type LifecycleRecorders =
    Arc<dyn Fn(&str) -> Option<Arc<dyn SessionLifecycleRecorder>> + Send + Sync>;

/// Feeds each session's lifecycle — a question or permission waiting, a turn left or started, an
/// end — to the [`SessionLifecycleRecorder`] of the session's OS user, which records it on the
/// session's item.
///
/// A session's queue is in its own OS user's sessions directory, so a recorder is asked for per OS
/// user, the first time one of that user's sessions is heard of, and kept. A session whose item is
/// not found — it is of no item, or its queue is on another host — changes nothing.
pub struct SessionLifecycleSubscriber {
    recorders: LifecycleRecorders,
    known: Mutex<HashMap<String, Arc<dyn SessionLifecycleRecorder>>>,
}

impl SessionLifecycleSubscriber {
    pub fn new(recorders: LifecycleRecorders) -> Self {
        Self {
            recorders,
            known: Mutex::new(HashMap::new()),
        }
    }

    /// The recorder for `os_user`'s queues, or `None` when that user has none.
    fn recorder_for(&self, os_user: &str) -> Option<Arc<dyn SessionLifecycleRecorder>> {
        let mut known = self.known.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(recorder) = known.get(os_user) {
            return Some(Arc::clone(recorder));
        }
        let recorder = (self.recorders)(os_user)?;
        known.insert(os_user.to_string(), Arc::clone(&recorder));
        Some(recorder)
    }
}

#[async_trait]
impl SessionNotificationSubscriber for SessionLifecycleSubscriber {
    fn name(&self) -> &'static str {
        "queue-session-lifecycle"
    }

    fn wants(&self, notification: &SessionNotification) -> bool {
        lifecycle_of(notification).is_some()
    }

    async fn deliver(&self, notification: &SessionNotification) -> anyhow::Result<()> {
        let Some(lifecycle) = lifecycle_of(notification) else {
            return Ok(());
        };
        let Some(recorder) = self.recorder_for(&notification.os_user) else {
            log::debug!(
                "OS user {} has no work queues here; the lifecycle of session {} is not recorded",
                notification.os_user,
                notification.session_id
            );
            return Ok(());
        };
        recorder
            .on_lifecycle(&notification.session_id, &lifecycle)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tddy_daemon_kernel_api::api::session_notification::{
        SessionEndNotice, SessionNotificationKind, SessionNotificationSource,
    };
    use tddy_work_queue_api::api::state_sync::StateSyncError;
    use tddy_work_queue_rules::item_signals::SessionLifecycle;

    use super::*;

    /// Remembers what it was asked to record, as `(session, lifecycle)`.
    #[derive(Default)]
    struct RecordedLifecycles(Mutex<Vec<(String, SessionLifecycle)>>);

    #[async_trait]
    impl SessionLifecycleRecorder for RecordedLifecycles {
        async fn on_lifecycle(
            &self,
            session_id: &str,
            lifecycle: &SessionLifecycle,
        ) -> Result<(), StateSyncError> {
            self.0
                .lock()
                .unwrap()
                .push((session_id.to_string(), lifecycle.clone()));
            Ok(())
        }
    }

    /// Ada has a recorder; anyone else has no queues here. `asked` counts the factory's calls.
    struct AdasQueues {
        recorded: Arc<RecordedLifecycles>,
        asked: Arc<AtomicUsize>,
        subscriber: SessionLifecycleSubscriber,
    }

    fn adas_queues() -> AdasQueues {
        let recorded = Arc::new(RecordedLifecycles::default());
        let asked = Arc::new(AtomicUsize::new(0));
        let (for_ada, counted) = (Arc::clone(&recorded), Arc::clone(&asked));
        let subscriber = SessionLifecycleSubscriber::new(Arc::new(move |os_user| {
            counted.fetch_add(1, Ordering::SeqCst);
            (os_user == "ada").then(|| Arc::clone(&for_ada) as Arc<dyn SessionLifecycleRecorder>)
        }));
        AdasQueues {
            recorded,
            asked,
            subscriber,
        }
    }

    fn of_worker(os_user: &str, source: SessionNotificationSource) -> SessionNotification {
        SessionNotification {
            session_id: "worker".to_string(),
            os_user: os_user.to_string(),
            label: "worker".to_string(),
            kind: SessionNotificationKind::Activity,
            source,
            text: String::new(),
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
    async fn a_sessions_lifecycle_reaches_the_recorder_of_its_os_user() {
        let world = adas_queues();
        let end = SessionNotification {
            ended: Some(SessionEndNotice {
                outcome: "exit code 3".to_string(),
                exit_code: Some(3),
            }),
            ..of_worker("ada", SessionNotificationSource::SessionEnded)
        };

        world.subscriber.deliver(&end).await.unwrap();

        assert_eq!(
            *world.recorded.0.lock().unwrap(),
            vec![(
                "worker".to_string(),
                SessionLifecycle::Ended {
                    outcome: "exit code 3".to_string(),
                    failed: true,
                }
            )]
        );
    }

    #[tokio::test]
    async fn the_recorder_of_an_os_user_is_asked_for_once() {
        let world = adas_queues();

        for source in [
            SessionNotificationSource::BecameActive,
            SessionNotificationSource::BecameIdle,
        ] {
            world
                .subscriber
                .deliver(&of_worker("ada", source))
                .await
                .unwrap();
        }

        assert_eq!(world.asked.load(Ordering::SeqCst), 1);
        assert_eq!(
            *world.recorded.0.lock().unwrap(),
            vec![
                ("worker".to_string(), SessionLifecycle::Running),
                ("worker".to_string(), SessionLifecycle::IdleAfterTurn),
            ]
        );
    }

    #[tokio::test]
    async fn an_os_user_with_no_queues_here_records_nothing() {
        let world = adas_queues();

        let active = of_worker("bob", SessionNotificationSource::BecameActive);
        world.subscriber.deliver(&active).await.unwrap();

        assert!(world.recorded.0.lock().unwrap().is_empty());
    }

    #[test]
    fn only_a_sessions_lifecycle_is_wanted_never_the_queues_own_activity() {
        let world = adas_queues();

        let wants = |source| world.subscriber.wants(&of_worker("ada", source));

        assert!(wants(SessionNotificationSource::BecameIdle));
        assert!(!wants(SessionNotificationSource::WorkQueue));
        assert!(!wants(SessionNotificationSource::Agent));
    }
}
