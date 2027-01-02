//! One reconciler per followed target session, run every [`RECONCILE_EVERY`] and whenever the
//! session raises a notification.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use tddy_agent_launch::remote_hook_follower::HookFeed;
use tddy_daemon_kernel_api::api::session_notification::SessionNotification;
use tddy_session_activity_api::api::notification_subscriber::SessionNotificationSubscriber;
use tddy_work_queue_api::api::state_sync::TargetReconcile;
use tokio::sync::Notify;

/// How often a followed session's state is read when nothing nudges it.
pub const RECONCILE_EVERY: Duration = Duration::from_secs(15);

/// The hook feed of a followed session, or `None` for one no hook follower reads. The daemon fills
/// it from its follower registry.
pub type FollowedFeeds = Arc<dyn Fn(&str) -> Option<HookFeed> + Send + Sync>;

/// What reconciles the session of an OS user: `(os_user, session_id, feed)`, or `None` when the
/// session is of no item or its queue is not on this host.
pub type TargetReconcilers =
    Arc<dyn Fn(&str, &str, &HookFeed) -> Option<Arc<dyn TargetReconcile>> + Send + Sync>;

/// The bus subscriber that keeps one reconciler per followed target session running.
///
/// A session is taken up by its first notification — a hook line, a follower's own stall or
/// resume — and then read every [`RECONCILE_EVERY`] for as long as a hook follower is registered
/// for it, and at once on each further notification: a line the follower delivered is read while
/// it is fresh. Reads are bounded, and a failing pass is logged and tried again on the next tick.
pub struct TargetMonitors {
    feeds: FollowedFeeds,
    reconcilers: TargetReconcilers,
    every: Duration,
    /// The nudge of each session whose reconciler runs.
    running: Arc<Mutex<HashMap<String, Arc<Notify>>>>,
}

impl TargetMonitors {
    pub fn new(feeds: FollowedFeeds, reconcilers: TargetReconcilers) -> Self {
        Self::every(RECONCILE_EVERY, feeds, reconcilers)
    }

    /// [`Self::new`], reading every `every`.
    pub fn every(every: Duration, feeds: FollowedFeeds, reconcilers: TargetReconcilers) -> Self {
        Self {
            feeds,
            reconcilers,
            every,
            running: Arc::default(),
        }
    }

    /// How many sessions have a reconciler running.
    pub fn running(&self) -> usize {
        self.running.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    fn start(&self, os_user: &str, session_id: &str, reconciler: Arc<dyn TargetReconcile>) {
        let nudge = Arc::new(Notify::new());
        self.running
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(session_id.to_string(), Arc::clone(&nudge));
        let (feeds, running, every) = (
            Arc::clone(&self.feeds),
            Arc::clone(&self.running),
            self.every,
        );
        let (session_id, os_user) = (session_id.to_string(), os_user.to_string());
        tokio::spawn(async move {
            loop {
                if let Err(error) = reconciler.reconcile().await {
                    log::warn!("item state of target session {session_id} ({os_user}): {error}");
                }
                let _ = tokio::time::timeout(every, nudge.notified()).await;
                if feeds(&session_id).is_none() {
                    running
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .remove(&session_id);
                    return;
                }
            }
        });
    }
}

#[async_trait]
impl SessionNotificationSubscriber for TargetMonitors {
    fn name(&self) -> &'static str {
        "target-item-state"
    }

    fn wants(&self, notification: &SessionNotification) -> bool {
        (self.feeds)(&notification.session_id).is_some()
    }

    async fn deliver(&self, notification: &SessionNotification) -> anyhow::Result<()> {
        let nudge = self
            .running
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&notification.session_id)
            .cloned();
        if let Some(nudge) = nudge {
            nudge.notify_one();
            return Ok(());
        }
        let Some(feed) = (self.feeds)(&notification.session_id) else {
            return Ok(());
        };
        match (self.reconcilers)(&notification.os_user, &notification.session_id, &feed) {
            Some(reconciler) => {
                self.start(&notification.os_user, &notification.session_id, reconciler)
            }
            None => log::debug!(
                "target session {} has no work item on this host; its state is not read",
                notification.session_id
            ),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use pretty_assertions::assert_eq;
    use tddy_daemon_kernel_api::api::session_notification::{
        SessionNotificationKind, SessionNotificationSource,
    };
    use tddy_session_lifecycle_testing::AShellOfThisMachine;
    use tddy_work_queue_api::api::state_sync::StateSyncError;
    use tokio::sync::mpsc;
    use tokio::time::Instant;

    use super::*;

    const EVERY: Duration = Duration::from_secs(15);

    /// Tells each pass it is run, and that it is dropped when its monitor ends.
    struct APass {
        passes: mpsc::UnboundedSender<()>,
        ended: mpsc::UnboundedSender<()>,
    }

    #[async_trait]
    impl TargetReconcile for APass {
        async fn reconcile(&self) -> Result<(), StateSyncError> {
            let _ = self.passes.send(());
            Ok(())
        }
    }

    impl Drop for APass {
        fn drop(&mut self) {
            let _ = self.ended.send(());
        }
    }

    struct AFollowedSession {
        monitors: TargetMonitors,
        followed: Arc<AtomicBool>,
        passes: mpsc::UnboundedReceiver<()>,
        ended: mpsc::UnboundedReceiver<()>,
    }

    /// Session `s1` is followed and is of an item; its passes are counted.
    fn a_followed_session() -> AFollowedSession {
        let followed = Arc::new(AtomicBool::new(true));
        let (passes_tx, passes) = mpsc::unbounded_channel();
        let (ended_tx, ended) = mpsc::unbounded_channel();
        let is_followed = Arc::clone(&followed);
        let feeds: FollowedFeeds = Arc::new(move |session: &str| {
            (session == "s1" && is_followed.load(Ordering::SeqCst)).then(|| {
                HookFeed::new(
                    Arc::new(AShellOfThisMachine),
                    "/work".into(),
                    tddy_agent_launch::remote_hook_follower::FollowOffset::in_memory(),
                )
            })
        });
        let reconcilers: TargetReconcilers = Arc::new(move |_: &str, _: &str, _: &HookFeed| {
            Some(Arc::new(APass {
                passes: passes_tx.clone(),
                ended: ended_tx.clone(),
            }) as Arc<dyn TargetReconcile>)
        });
        AFollowedSession {
            monitors: TargetMonitors::every(EVERY, feeds, reconcilers),
            followed,
            passes,
            ended,
        }
    }

    fn a_notification_of(session_id: &str) -> SessionNotification {
        SessionNotification {
            label: session_id.to_string(),
            session_id: session_id.to_string(),
            os_user: "ada".to_string(),
            kind: SessionNotificationKind::Activity,
            source: SessionNotificationSource::ActivityStatus,
            text: "a hook line".to_string(),
            agent: None,
            question: None,
            ended: None,
            activity_status: None,
            message: None,
            activity: None,
            at_unix_ms: 0,
            captured: None,
            passphrase: None,
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_followed_sessions_first_notification_starts_a_pass_and_then_one_every_interval() {
        // Given
        let mut session = a_followed_session();

        // When
        session
            .monitors
            .deliver(&a_notification_of("s1"))
            .await
            .unwrap();
        let started = Instant::now();
        session.passes.recv().await.unwrap();
        session.passes.recv().await.unwrap();

        // Then — the first pass at once, the second one interval later, with nothing nudging it
        assert_eq!(started.elapsed(), EVERY);
    }

    #[tokio::test(start_paused = true)]
    async fn a_notification_of_a_running_session_is_read_at_once_not_at_the_next_tick() {
        // Given — a running monitor that has made its first pass
        let mut session = a_followed_session();
        session
            .monitors
            .deliver(&a_notification_of("s1"))
            .await
            .unwrap();
        session.passes.recv().await.unwrap();
        let nudged = Instant::now();

        // When
        session
            .monitors
            .deliver(&a_notification_of("s1"))
            .await
            .unwrap();
        session.passes.recv().await.unwrap();

        // Then
        assert_eq!(nudged.elapsed(), Duration::ZERO);
        assert_eq!(session.monitors.running(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_session_whose_follower_is_gone_ends_its_monitor() {
        // Given
        let mut session = a_followed_session();
        session
            .monitors
            .deliver(&a_notification_of("s1"))
            .await
            .unwrap();
        session.passes.recv().await.unwrap();

        // When — the follower is removed, and the session speaks once more
        session.followed.store(false, Ordering::SeqCst);
        session
            .monitors
            .deliver(&a_notification_of("s1"))
            .await
            .unwrap();

        // Then — no further pass: the monitor ended and dropped its reconciler
        session.ended.recv().await.unwrap();
        assert_eq!(session.monitors.running(), 0);
    }

    #[test]
    fn a_session_no_hook_follower_reads_is_not_wanted() {
        let session = a_followed_session();

        assert_eq!(
            (
                session.monitors.wants(&a_notification_of("s1")),
                session.monitors.wants(&a_notification_of("someone-else")),
            ),
            (true, false)
        );
    }

    #[tokio::test]
    async fn a_session_of_no_item_on_this_host_starts_no_monitor() {
        // Given — a reconciler factory that finds no item
        let feeds: FollowedFeeds = Arc::new(|_: &str| {
            Some(HookFeed::new(
                Arc::new(AShellOfThisMachine),
                "/work".into(),
                tddy_agent_launch::remote_hook_follower::FollowOffset::in_memory(),
            ))
        });
        let monitors = TargetMonitors::every(
            EVERY,
            feeds,
            Arc::new(|_: &str, _: &str, _: &HookFeed| None),
        );

        // When
        monitors.deliver(&a_notification_of("s1")).await.unwrap();

        // Then
        assert_eq!(monitors.running(), 0);
    }
}
