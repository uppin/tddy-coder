//! An announcement from the codebase-connection watcher never holds its synchronous caller — the
//! peer-discovery tick, on a runtime worker — for longer than `OFFER_WAIT`, however slowly a
//! subscriber delivers. The 2026-12-04 Desktop log showed that tick stalling for 50–180 s at a time.

use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use tddy_daemon_kernel_api::api::session_notification::SessionNotification;
use tddy_session_activity::codebase_connection::{CodebaseConnectionWatcher, SubscriberLiveness};
use tddy_session_activity::session_notifications::SessionNotificationBus;
use tddy_session_activity_api::api::notification_subscriber::SessionNotificationSubscriber;
use tddy_session_activity_rules::codebase_connection::CodebaseHostSubscription;

const SESSION: &str = "01a1fdd8-0000-7000-8000-0000000000c1";
const STUDIO: &str = "mac-studio";
const DEBOUNCE: u64 = 10_000;

struct Everyone;

impl SubscriberLiveness for Everyone {
    fn is_live(&self, _session_id: &str) -> bool {
        true
    }
}

/// A subscriber that delivers like a chat API on a bad network: not until the test lets it.
struct ASlowChannel {
    gate: tokio::sync::Semaphore,
    delivered: Mutex<mpsc::Sender<String>>,
    deliveries: Mutex<mpsc::Receiver<String>>,
}

impl ASlowChannel {
    fn closed() -> Arc<Self> {
        let (delivered, deliveries) = mpsc::channel();
        Arc::new(Self {
            gate: tokio::sync::Semaphore::new(0),
            delivered: Mutex::new(delivered),
            deliveries: Mutex::new(deliveries),
        })
    }

    fn let_through(&self, deliveries: usize) {
        self.gate.add_permits(deliveries);
    }

    /// The session of the next notification delivered within `within`, if any.
    fn next_delivery(&self, within: Duration) -> Option<String> {
        self.deliveries.lock().unwrap().recv_timeout(within).ok()
    }
}

#[async_trait::async_trait]
impl SessionNotificationSubscriber for ASlowChannel {
    fn name(&self) -> &'static str {
        "a-slow-channel"
    }

    fn wants(&self, _notification: &SessionNotification) -> bool {
        true
    }

    async fn deliver(&self, notification: &SessionNotification) -> anyhow::Result<()> {
        self.gate.acquire().await?.forget();
        let _ = self
            .delivered
            .lock()
            .unwrap()
            .send(notification.session_id.clone());
        Ok(())
    }
}

fn a_watcher_publishing_to(channel: &Arc<ASlowChannel>) -> Arc<CodebaseConnectionWatcher> {
    let bus = Arc::new(SessionNotificationBus::new().with_subscriber(Arc::clone(channel)));
    let watcher = CodebaseConnectionWatcher::new(bus, Arc::new(Everyone), DEBOUNCE);
    watcher.subscribe(CodebaseHostSubscription {
        session_id: SESSION.to_string(),
        os_user: "dev".to_string(),
        project_id: "019d105b-ac0f-78d3-9a89-409731145a3a".to_string(),
        label: "tddy-coder".to_string(),
        codebase_host: STUDIO.to_string(),
    });
    Arc::new(watcher)
}

/// Run the discovery tick's call on a thread of its own and say whether it came back within `within`.
fn returns_within(watcher: &Arc<CodebaseConnectionWatcher>, within: Duration) -> bool {
    let (done, returned) = mpsc::channel();
    let watcher = Arc::clone(watcher);
    std::thread::spawn(move || {
        // The host is seen: a `connected` announcement for the session watching it.
        watcher.on_peers(&[STUDIO.to_string()], 1_000);
        let _ = done.send(());
    });
    returned.recv_timeout(within).is_ok()
}

#[test]
fn an_announcement_returns_to_the_discovery_tick_while_a_slow_subscriber_is_still_delivering() {
    // Given a subscriber that has not been let through
    let channel = ASlowChannel::closed();
    let watcher = a_watcher_publishing_to(&channel);

    // When the discovery tick reports the host
    let returned = returns_within(&watcher, CodebaseConnectionWatcher::OFFER_WAIT * 4);
    channel.let_through(16);

    // Then
    assert!(returned, "the tick was held until the subscriber delivered");
}

#[test]
fn an_announcement_held_back_by_a_slow_subscriber_is_still_delivered_once_it_answers() {
    // Given a tick that returned while the subscriber was still closed
    let channel = ASlowChannel::closed();
    let watcher = a_watcher_publishing_to(&channel);
    let returned = returns_within(&watcher, CodebaseConnectionWatcher::OFFER_WAIT * 4);

    // When the subscriber answers
    channel.let_through(16);

    // Then
    assert_eq!(
        (returned, channel.next_delivery(Duration::from_secs(5))),
        (true, Some(SESSION.to_string()))
    );
}
