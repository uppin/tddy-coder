//! `WatchSessions`' feed: one shared, pushed session list per user — a snapshot, then upserts and
//! removals — listing this host on a nudge or a slow fallback and each peer on its own pacing,
//! once for every watcher together.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::StreamExt as _;
use tddy_agent_launch::session_list_feed::{
    FeedPacing, PeerSessionLister, SessionListEvents, SessionListFeed, SessionLister,
};
use tddy_rpc::Status;
use tddy_service::proto::session::session_list_event::Event;
use tddy_service::proto::session::{SessionEntry, SessionListSnapshot, SessionRemoved};

const THIS_HOST: &str = "mac-studio";
const PEER: &str = "udoo";

fn a_session(session_id: &str, host: &str, status: &str) -> SessionEntry {
    SessionEntry {
        session_id: session_id.to_string(),
        daemon_instance_id: host.to_string(),
        status: status.to_string(),
        ..SessionEntry::default()
    }
}

/// This host's sessions, changed by the test as a session would start, change or end.
#[derive(Default)]
struct ThisHost {
    sessions: Mutex<Vec<SessionEntry>>,
}

impl ThisHost {
    fn holding(sessions: Vec<SessionEntry>) -> Arc<Self> {
        Arc::new(Self {
            sessions: Mutex::new(sessions),
        })
    }
    fn now_holds(&self, sessions: Vec<SessionEntry>) {
        *self.sessions.lock().unwrap() = sessions;
    }
}

#[async_trait::async_trait]
impl SessionLister for ThisHost {
    async fn list_own(&self) -> Result<Vec<SessionEntry>, Status> {
        Ok(self.sessions.lock().unwrap().clone())
    }
}

/// One peer that always answers the same, remembering when it was asked.
struct APeer {
    sessions: Vec<SessionEntry>,
    asked_at: Mutex<Vec<tokio::time::Instant>>,
}

impl APeer {
    fn answering(sessions: Vec<SessionEntry>) -> Arc<Self> {
        Arc::new(Self {
            sessions,
            asked_at: Mutex::new(Vec::new()),
        })
    }
    fn times_asked(&self) -> usize {
        self.asked_at.lock().unwrap().len()
    }
    fn seconds_between_asks(&self) -> Vec<u64> {
        let asked = self.asked_at.lock().unwrap();
        asked.windows(2).map(|w| (w[1] - w[0]).as_secs()).collect()
    }
}

#[async_trait::async_trait]
impl PeerSessionLister for APeer {
    fn peers(&self) -> Vec<String> {
        vec![PEER.to_string()]
    }
    async fn list_peer(&self, _peer: &str) -> Result<Vec<SessionEntry>, String> {
        self.asked_at
            .lock()
            .unwrap()
            .push(tokio::time::Instant::now());
        Ok(self.sessions.clone())
    }
}

fn a_feed(this_host: &Arc<ThisHost>, peer: &Arc<APeer>) -> Arc<SessionListFeed> {
    SessionListFeed::new(
        Arc::clone(this_host) as Arc<dyn SessionLister>,
        Arc::clone(peer) as Arc<dyn PeerSessionLister>,
        FeedPacing::default(),
    )
}

async fn next_event(events: &mut SessionListEvents) -> Option<Event> {
    tokio::time::timeout(Duration::from_secs(1), events.next())
        .await
        .ok()
        .flatten()
        .and_then(|e| e.event)
}

fn a_snapshot_of(sessions: Vec<SessionEntry>) -> Event {
    Event::Snapshot(SessionListSnapshot {
        sessions,
        unreachable_hosts: Vec::new(),
    })
}

#[tokio::test(start_paused = true)]
async fn a_watcher_receives_a_snapshot_then_an_upsert_when_a_session_starts() {
    // Given
    let this_host = ThisHost::holding(vec![a_session("s-1", THIS_HOST, "active")]);
    let feed = a_feed(&this_host, &APeer::answering(vec![]));
    let mut events = feed.watch(false);
    let snapshot = next_event(&mut events).await;

    // When a session starts and its notification nudges the feed
    this_host.now_holds(vec![
        a_session("s-1", THIS_HOST, "active"),
        a_session("s-2", THIS_HOST, "active"),
    ]);
    feed.nudge();

    // Then
    assert_eq!(
        (snapshot, next_event(&mut events).await),
        (
            Some(a_snapshot_of(vec![a_session("s-1", THIS_HOST, "active")])),
            Some(Event::Upsert(a_session("s-2", THIS_HOST, "active")))
        )
    );
}

#[tokio::test(start_paused = true)]
async fn a_changed_session_is_pushed_as_an_upsert_of_its_new_entry() {
    // Given
    let this_host = ThisHost::holding(vec![a_session("s-1", THIS_HOST, "active")]);
    let feed = a_feed(&this_host, &APeer::answering(vec![]));
    let mut events = feed.watch(false);
    let _snapshot = next_event(&mut events).await;

    // When
    this_host.now_holds(vec![a_session("s-1", THIS_HOST, "idle")]);
    feed.nudge();

    // Then
    assert_eq!(
        next_event(&mut events).await,
        Some(Event::Upsert(a_session("s-1", THIS_HOST, "idle")))
    );
}

#[tokio::test(start_paused = true)]
async fn a_deleted_session_is_pushed_as_a_removal() {
    // Given
    let this_host = ThisHost::holding(vec![a_session("s-1", THIS_HOST, "active")]);
    let feed = a_feed(&this_host, &APeer::answering(vec![]));
    let mut events = feed.watch(false);
    let _snapshot = next_event(&mut events).await;

    // When
    this_host.now_holds(vec![]);
    feed.nudge();

    // Then
    assert_eq!(
        next_event(&mut events).await,
        Some(Event::Removed(SessionRemoved {
            session_id: "s-1".to_string(),
            daemon_instance_id: THIS_HOST.to_string(),
        }))
    );
}

#[tokio::test(start_paused = true)]
async fn a_change_nobody_announced_is_pushed_within_the_fallback_interval() {
    // Given
    let this_host = ThisHost::holding(vec![]);
    let feed = a_feed(&this_host, &APeer::answering(vec![]));
    let mut events = feed.watch(false);
    let _snapshot = next_event(&mut events).await;

    // When a session appears without a notification, and the fallback interval passes
    this_host.now_holds(vec![a_session("s-9", THIS_HOST, "active")]);
    tokio::time::sleep(FeedPacing::default().own_fallback + Duration::from_secs(1)).await;

    // Then
    assert_eq!(
        next_event(&mut events).await,
        Some(Event::Upsert(a_session("s-9", THIS_HOST, "active")))
    );
}

#[tokio::test(start_paused = true)]
async fn a_watcher_with_peers_gets_the_peers_sessions_in_its_snapshot() {
    // Given
    let this_host = ThisHost::holding(vec![a_session("s-1", THIS_HOST, "active")]);
    let peer = APeer::answering(vec![a_session("p-1", PEER, "active")]);
    let feed = a_feed(&this_host, &peer);

    // When
    let mut events = feed.watch(true);

    // Then
    assert_eq!(
        next_event(&mut events).await,
        Some(a_snapshot_of(vec![
            a_session("s-1", THIS_HOST, "active"),
            a_session("p-1", PEER, "active"),
        ]))
    );
}

#[tokio::test(start_paused = true)]
async fn two_watchers_cause_one_listing_of_each_peer_per_interval() {
    // Given two tabs watching with peers
    let peer = APeer::answering(vec![a_session("p-1", PEER, "active")]);
    let feed = a_feed(&ThisHost::holding(vec![]), &peer);
    let mut first_tab = feed.watch(true);
    let mut second_tab = feed.watch(true);
    let _ = (
        next_event(&mut first_tab).await,
        next_event(&mut second_tab).await,
    );

    // When one peer interval passes
    tokio::time::sleep(FeedPacing::default().peer_first + Duration::from_secs(1)).await;

    // Then — once for the snapshot both tabs share, once for the interval
    assert_eq!(peer.times_asked(), 2);
}

#[tokio::test(start_paused = true)]
async fn an_unchanged_peer_is_listed_less_often_up_to_sixty_seconds() {
    // Given a peer whose sessions never change
    let peer = APeer::answering(vec![a_session("p-1", PEER, "active")]);
    let feed = a_feed(&ThisHost::holding(vec![]), &peer);
    let mut tab = feed.watch(true);
    let _snapshot = next_event(&mut tab).await;

    // When three minutes pass
    tokio::time::sleep(Duration::from_secs(180)).await;

    // Then
    assert_eq!(peer.seconds_between_asks(), vec![15, 30, 60, 60]);
}
