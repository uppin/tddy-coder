//! `WatchSessions`' feed: one shared, pushed session list per user — a snapshot, then upserts and
//! removals — listing this host on a nudge or a slow fallback and each peer on its own pacing,
//! once for every watcher together.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::StreamExt as _;
use tddy_agent_launch::session_list_feed::{
    FeedPacing, PeerListing, PeerSessionLister, SessionListEvents, SessionListFeed, SessionLister,
};
use tddy_rpc::Status;
use tddy_service_interface::proto::session::session_list_event::Event;
use tddy_service_interface::proto::session::{SessionEntry, SessionListSnapshot, SessionRemoved};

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
    async fn list_peer(&self, _peer: &str, _include_starts: bool) -> Result<PeerListing, String> {
        self.asked_at
            .lock()
            .unwrap()
            .push(tokio::time::Instant::now());
        Ok(PeerListing {
            sessions: self.sessions.clone(),
            starts: Vec::new(),
        })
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
    match next_outcome(events).await {
        Some(Ok(event)) => Some(event),
        Some(Err(_)) | None => None,
    }
}

fn a_snapshot_of(sessions: Vec<SessionEntry>) -> Event {
    Event::Snapshot(SessionListSnapshot {
        sessions,
        unreachable_hosts: Vec::new(),
        starts: Vec::new(),
    })
}

#[tokio::test(start_paused = true)]
async fn a_watcher_receives_a_snapshot_then_an_upsert_when_a_session_starts() {
    // Given
    let this_host = ThisHost::holding(vec![a_session("s-1", THIS_HOST, "active")]);
    let feed = a_feed(&this_host, &APeer::answering(vec![]));
    let mut events = feed.watch(false, false);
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
    let mut events = feed.watch(false, false);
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
    let mut events = feed.watch(false, false);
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
    let mut events = feed.watch(false, false);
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
    let mut events = feed.watch(true, false);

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
    let mut first_tab = feed.watch(true, false);
    let mut second_tab = feed.watch(true, false);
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
    let mut tab = feed.watch(true, false);
    let _snapshot = next_event(&mut tab).await;

    // When three minutes pass
    tokio::time::sleep(Duration::from_secs(180)).await;

    // Then
    assert_eq!(peer.seconds_between_asks(), vec![15, 30, 60, 60]);
}

/// This host's sessions, which the test can break: its lister fails (or panics) while broken,
/// and recovers when mended.
#[derive(Clone, Copy)]
enum ListingHealth {
    Whole,
    Fails,
    Panics,
}

struct BreakableHost {
    sessions: Mutex<Vec<SessionEntry>>,
    health: Mutex<ListingHealth>,
}

impl BreakableHost {
    fn holding(sessions: Vec<SessionEntry>) -> Arc<Self> {
        Arc::new(Self {
            sessions: Mutex::new(sessions),
            health: Mutex::new(ListingHealth::Whole),
        })
    }
    fn now_holds(&self, sessions: Vec<SessionEntry>) {
        *self.sessions.lock().unwrap() = sessions;
    }
    /// While broken, the listing answers a failure instead of the sessions.
    fn fails_until_mended(&self) {
        *self.health.lock().unwrap() = ListingHealth::Fails;
    }
    /// While broken, the listing panics instead of answering.
    fn panics_until_mended(&self) {
        *self.health.lock().unwrap() = ListingHealth::Panics;
    }
    fn mends(&self) {
        *self.health.lock().unwrap() = ListingHealth::Whole;
    }
}

#[async_trait::async_trait]
impl SessionLister for BreakableHost {
    async fn list_own(&self) -> Result<Vec<SessionEntry>, Status> {
        // Bound, not matched in place: the health guard must be gone before the panic arm
        // unwinds, or the panic poisons the very mutex the mending has to write through.
        let health = *self.health.lock().unwrap();
        match health {
            ListingHealth::Panics => panic!("the listing broke"),
            ListingHealth::Fails => Err(Status::internal("the listing broke")),
            ListingHealth::Whole => Ok(self.sessions.lock().unwrap().clone()),
        }
    }
}

fn a_broken_feed(this_host: &Arc<BreakableHost>) -> Arc<SessionListFeed> {
    let answering_nothing = APeer::answering(vec![]);
    SessionListFeed::new(
        Arc::clone(this_host) as Arc<dyn SessionLister>,
        Arc::clone(&answering_nothing) as Arc<dyn PeerSessionLister>,
        FeedPacing {
            // The fallback re-lists a failed listing; one second keeps the test quick.
            own_fallback: Duration::from_secs(1),
            ..FeedPacing::default()
        },
    )
}

/// The stream's next outcome: an event, or the error that ends the stream.
async fn next_outcome(events: &mut SessionListEvents) -> Option<Result<Event, Status>> {
    tokio::time::timeout(Duration::from_secs(5), events.next())
        .await
        .ok()
        .flatten()
        .map(|outcome| {
            outcome.and_then(|event| {
                event
                    .event
                    .ok_or_else(|| Status::internal("an event without a kind"))
            })
        })
}

#[tokio::test(start_paused = true)]
async fn a_watchers_stream_ends_with_an_error_when_the_feeds_listing_task_dies() {
    // Given a watcher whose feed listed this host once
    let this_host = BreakableHost::holding(vec![a_session("s-1", THIS_HOST, "active")]);
    let feed = a_broken_feed(&this_host);
    let mut events = feed.watch(false, false);
    assert_eq!(
        next_event(&mut events).await,
        Some(a_snapshot_of(vec![a_session("s-1", THIS_HOST, "active")]))
    );

    // When the listing task dies mid-life
    this_host.panics_until_mended();
    feed.nudge();

    // Then the watcher is not left on a quiet stream: its stream ends with an error
    assert!(
        matches!(next_outcome(&mut events).await, Some(Err(_))),
        "a dead listing task must end its watchers' streams with an error, not leave them quiet"
    );
}

#[tokio::test(start_paused = true)]
async fn a_watch_opened_after_the_listing_task_died_gets_a_fresh_snapshot() {
    // Given a feed whose listing task died (its watcher saw the stream end with an error)
    let this_host = BreakableHost::holding(vec![a_session("s-1", THIS_HOST, "active")]);
    let feed = a_broken_feed(&this_host);
    let mut first = feed.watch(false, false);
    let _ = next_outcome(&mut first).await;
    this_host.panics_until_mended();
    feed.nudge();
    assert!(
        matches!(next_outcome(&mut first).await, Some(Err(_))),
        "given: the listing task was to die, ending its watcher's stream"
    );

    // When the lister mends and a new watch opens
    this_host.mends();
    this_host.now_holds(vec![
        a_session("s-1", THIS_HOST, "active"),
        a_session("s-2", THIS_HOST, "active"),
    ]);
    let mut reopened = feed.watch(false, false);

    // Then the reopened watch snapshots the mended listing — the task is replaced, not mourned
    assert_eq!(
        next_event(&mut reopened).await,
        Some(a_snapshot_of(vec![
            a_session("s-1", THIS_HOST, "active"),
            a_session("s-2", THIS_HOST, "active"),
        ]))
    );
}

#[tokio::test(start_paused = true)]
async fn a_watcher_is_told_when_the_feed_cannot_list_this_host() {
    // Given a feed whose lister fails every listing
    let this_host = BreakableHost::holding(vec![a_session("s-1", THIS_HOST, "active")]);
    this_host.fails_until_mended();
    let feed = a_broken_feed(&this_host);
    let mut events = feed.watch(false, false);

    // When listings keep failing across the feed's fallback interval
    tokio::time::sleep(Duration::from_secs(3)).await;

    // Then the watcher is not left on a quiet stream that shows a stale list:
    // its stream ends with an error naming the failure
    assert!(
        matches!(next_outcome(&mut events).await, Some(Err(status)) if status.message().contains("listing")),
        "a feed that cannot list must tell its watchers, not leave them on a stale quiet list"
    );
}

#[tokio::test(start_paused = true)]
async fn a_reopened_watch_snapshots_the_hosts_current_answer_not_the_last_listing() {
    // Given a feed that listed this host once, with a watcher on it
    let this_host = ThisHost::holding(vec![]);
    let feed = a_feed(&this_host, &APeer::answering(vec![]));
    let mut open = feed.watch(false, false);
    let _ = next_event(&mut open).await;

    // When a session starts without anything announcing it, and the drawer repairs
    // its watch (the manual refresh, or a session action's repair)
    this_host.now_holds(vec![a_session("s-1", THIS_HOST, "active")]);
    let mut reopened = feed.watch(false, false);

    // Then the reopened watch's snapshot is the host's CURRENT answer, not the last listing
    assert_eq!(
        next_event(&mut reopened).await,
        Some(a_snapshot_of(vec![a_session("s-1", THIS_HOST, "active")])),
        "a repaired watch must ask the feed to re-list, or its snapshot repeats the stale one"
    );
}

// ── starts (`#start-tab` 3/8) ────────────────────────────────────────────────────────────────

use tddy_agent_launch::session_list_starts::StartLister;
use tddy_service_interface::proto::session::{
    SessionStartEntry, SessionStartRemoved, SessionStartState,
};

fn a_start(task_id: &str, state: SessionStartState, latest_line: &str) -> SessionStartEntry {
    SessionStartEntry {
        task_id: task_id.to_string(),
        daemon_instance_id: THIS_HOST.to_string(),
        project_id: "widgets".to_string(),
        state: state as i32,
        latest_line: latest_line.to_string(),
        ..SessionStartEntry::default()
    }
}

/// This host's starts, changed by the test as a start would progress or end.
#[derive(Default)]
struct ThisHostsStarts {
    starts: Mutex<Vec<SessionStartEntry>>,
}

impl ThisHostsStarts {
    fn holding(starts: Vec<SessionStartEntry>) -> Arc<Self> {
        Arc::new(Self {
            starts: Mutex::new(starts),
        })
    }
    fn now_holds(&self, starts: Vec<SessionStartEntry>) {
        *self.starts.lock().unwrap() = starts;
    }
}

#[async_trait::async_trait]
impl StartLister for ThisHostsStarts {
    async fn list_starts(&self) -> Result<Vec<SessionStartEntry>, Status> {
        Ok(self.starts.lock().unwrap().clone())
    }
}

fn a_feed_with_starts(
    this_host: &Arc<ThisHost>,
    starts: &Arc<ThisHostsStarts>,
) -> Arc<SessionListFeed> {
    SessionListFeed::new_with_starts(
        Arc::clone(this_host) as Arc<dyn SessionLister>,
        Arc::clone(starts) as Arc<dyn StartLister>,
        APeer::answering(vec![]) as Arc<dyn PeerSessionLister>,
        FeedPacing::default(),
    )
}

#[tokio::test(start_paused = true)]
async fn a_watcher_asking_for_starts_gets_them_in_its_snapshot() {
    // Given a host with one session and one running start
    let this_host = ThisHost::holding(vec![a_session("s-1", THIS_HOST, "active")]);
    let starts = ThisHostsStarts::holding(vec![a_start(
        "task-1",
        SessionStartState::SessionStartRunning,
        "Cloning repository",
    )]);
    let feed = a_feed_with_starts(&this_host, &starts);

    // When
    let mut events = feed.watch(false, true);

    // Then
    assert_eq!(
        next_event(&mut events).await,
        Some(Event::Snapshot(SessionListSnapshot {
            sessions: vec![a_session("s-1", THIS_HOST, "active")],
            unreachable_hosts: Vec::new(),
            starts: vec![a_start(
                "task-1",
                SessionStartState::SessionStartRunning,
                "Cloning repository"
            )],
        }))
    );
}

#[tokio::test(start_paused = true)]
async fn a_starts_newer_latest_line_is_pushed_as_an_upsert() {
    // Given a watcher that has its snapshot of a running start
    let this_host = ThisHost::holding(vec![]);
    let starts = ThisHostsStarts::holding(vec![a_start(
        "task-1",
        SessionStartState::SessionStartRunning,
        "Cloning repository",
    )]);
    let feed = a_feed_with_starts(&this_host, &starts);
    let mut events = feed.watch(false, true);
    let _snapshot = next_event(&mut events).await;

    // When its log gains a line and the feed is nudged
    starts.now_holds(vec![a_start(
        "task-1",
        SessionStartState::SessionStartRunning,
        "Receiving objects: 45%",
    )]);
    feed.nudge();

    // Then
    assert_eq!(
        next_event(&mut events).await,
        Some(Event::StartUpsert(a_start(
            "task-1",
            SessionStartState::SessionStartRunning,
            "Receiving objects: 45%"
        )))
    );
}

#[tokio::test(start_paused = true)]
async fn a_start_whose_session_is_listed_is_removed_as_its_session_is_upserted() {
    // Given a watcher that has its snapshot of a running start
    let this_host = ThisHost::holding(vec![]);
    let starts = ThisHostsStarts::holding(vec![a_start(
        "task-1",
        SessionStartState::SessionStartRunning,
        "Starting the agent",
    )]);
    let feed = a_feed_with_starts(&this_host, &starts);
    let mut events = feed.watch(false, true);
    let _snapshot = next_event(&mut events).await;

    // When the start succeeds with session s-9 and that session is listed
    starts.now_holds(vec![SessionStartEntry {
        session_id: "s-9".to_string(),
        ..a_start(
            "task-1",
            SessionStartState::SessionStartSucceeded,
            "Session s-9 started",
        )
    }]);
    this_host.now_holds(vec![a_session("s-9", THIS_HOST, "active")]);
    feed.nudge();

    // Then the watcher sees the session appear and the start go, in one listing
    let mut seen = vec![next_event(&mut events).await, next_event(&mut events).await];
    seen.sort_by_key(|event| format!("{event:?}"));
    assert_eq!(
        seen,
        vec![
            Some(Event::StartRemoved(SessionStartRemoved {
                task_id: "task-1".to_string(),
                daemon_instance_id: THIS_HOST.to_string(),
            })),
            Some(Event::Upsert(a_session("s-9", THIS_HOST, "active"))),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_watcher_not_asking_for_starts_never_sees_a_start_event() {
    // Given a watcher that did not ask for starts, on a host with a running start
    let this_host = ThisHost::holding(vec![]);
    let starts = ThisHostsStarts::holding(vec![a_start(
        "task-1",
        SessionStartState::SessionStartRunning,
        "Cloning repository",
    )]);
    let feed = a_feed_with_starts(&this_host, &starts);
    let mut events = feed.watch(false, false);
    let snapshot = next_event(&mut events).await;

    // When the start changes and then a session starts
    starts.now_holds(vec![a_start(
        "task-1",
        SessionStartState::SessionStartRunning,
        "Receiving objects: 45%",
    )]);
    feed.nudge();
    this_host.now_holds(vec![a_session("s-1", THIS_HOST, "active")]);
    feed.nudge();

    // Then its snapshot carries no start, and the next event it sees is the session's
    assert_eq!(
        (snapshot, next_event(&mut events).await),
        (
            Some(a_snapshot_of(vec![])),
            Some(Event::Upsert(a_session("s-1", THIS_HOST, "active")))
        )
    );
}

// ── a peer's starts (`#start-tab` 6/8) ───────────────────────────────────────────────────────

use tddy_service_interface::proto::session::{UnreachableSessionHost, UnreachableSessionHosts};

fn a_peers_start(task_id: &str, state: SessionStartState, latest_line: &str) -> SessionStartEntry {
    SessionStartEntry {
        daemon_instance_id: PEER.to_string(),
        ..a_start(task_id, state, latest_line)
    }
}

/// One peer whose sessions and starts the test changes, which the test can cut off, and which
/// remembers when it was asked and whether it was asked for its starts.
struct AStartingPeer {
    listing: Mutex<PeerListing>,
    unreachable: Mutex<Option<String>>,
    asked: Mutex<Vec<(tokio::time::Instant, bool)>>,
}

impl AStartingPeer {
    fn holding(sessions: Vec<SessionEntry>, starts: Vec<SessionStartEntry>) -> Arc<Self> {
        Arc::new(Self {
            listing: Mutex::new(PeerListing { sessions, starts }),
            unreachable: Mutex::new(None),
            asked: Mutex::new(Vec::new()),
        })
    }
    fn now_holds(&self, sessions: Vec<SessionEntry>, starts: Vec<SessionStartEntry>) {
        *self.listing.lock().unwrap() = PeerListing { sessions, starts };
    }
    fn becomes_unreachable(&self, reason: &str) {
        *self.unreachable.lock().unwrap() = Some(reason.to_string());
    }
    fn seconds_between_asks(&self) -> Vec<u64> {
        let asked = self.asked.lock().unwrap();
        asked
            .windows(2)
            .map(|w| (w[1].0 - w[0].0).as_secs())
            .collect()
    }
}

#[async_trait::async_trait]
impl PeerSessionLister for AStartingPeer {
    fn peers(&self) -> Vec<String> {
        vec![PEER.to_string()]
    }
    async fn list_peer(&self, _peer: &str, include_starts: bool) -> Result<PeerListing, String> {
        self.asked
            .lock()
            .unwrap()
            .push((tokio::time::Instant::now(), include_starts));
        if let Some(reason) = self.unreachable.lock().unwrap().clone() {
            return Err(reason);
        }
        let listing = self.listing.lock().unwrap().clone();
        Ok(PeerListing {
            starts: if include_starts {
                listing.starts
            } else {
                Vec::new()
            },
            ..listing
        })
    }
}

/// A feed over a host with no sessions and no starts of its own, and `peer`.
fn a_feed_with_a_starting_peer(peer: &Arc<AStartingPeer>) -> Arc<SessionListFeed> {
    SessionListFeed::new_with_starts(
        ThisHost::holding(vec![]) as Arc<dyn SessionLister>,
        ThisHostsStarts::holding(vec![]) as Arc<dyn StartLister>,
        Arc::clone(peer) as Arc<dyn PeerSessionLister>,
        FeedPacing::default(),
    )
}

/// The next `n` events, in a stable order — a listing's events carry no order between them.
async fn next_events_sorted(events: &mut SessionListEvents, n: usize) -> Vec<Option<Event>> {
    let mut seen = Vec::with_capacity(n);
    for _ in 0..n {
        seen.push(next_event(events).await);
    }
    seen.sort_by_key(|event| format!("{event:?}"));
    seen
}

#[tokio::test(start_paused = true)]
async fn a_peers_start_reaches_a_watcher_as_an_upsert_naming_the_peer() {
    // Given a watcher with peers and starts, and a peer with nothing starting yet
    let peer = AStartingPeer::holding(vec![], vec![]);
    let feed = a_feed_with_a_starting_peer(&peer);
    let mut events = feed.watch(true, true);
    let _snapshot = next_event(&mut events).await;

    // When a start begins on the peer and the peer is next listed
    peer.now_holds(
        vec![],
        vec![a_peers_start(
            "task-p1",
            SessionStartState::SessionStartRunning,
            "Cloning repository",
        )],
    );
    tokio::time::sleep(FeedPacing::default().peer_first + Duration::from_secs(1)).await;

    // Then
    assert_eq!(
        next_event(&mut events).await,
        Some(Event::StartUpsert(a_peers_start(
            "task-p1",
            SessionStartState::SessionStartRunning,
            "Cloning repository"
        )))
    );
}

#[tokio::test(start_paused = true)]
async fn a_peers_start_is_removed_once_the_peer_lists_its_session() {
    // Given a watcher whose snapshot holds a start running on the peer
    let peer = AStartingPeer::holding(
        vec![],
        vec![a_peers_start(
            "task-p1",
            SessionStartState::SessionStartRunning,
            "Starting the agent",
        )],
    );
    let feed = a_feed_with_a_starting_peer(&peer);
    let mut events = feed.watch(true, true);
    assert_eq!(
        next_event(&mut events).await,
        Some(Event::Snapshot(SessionListSnapshot {
            sessions: Vec::new(),
            unreachable_hosts: Vec::new(),
            starts: vec![a_peers_start(
                "task-p1",
                SessionStartState::SessionStartRunning,
                "Starting the agent"
            )],
        }))
    );

    // When the start's session p-9 is listed on the peer in its place
    peer.now_holds(vec![a_session("p-9", PEER, "active")], vec![]);
    tokio::time::sleep(FeedPacing::default().peer_first + Duration::from_secs(1)).await;

    // Then
    assert_eq!(
        next_events_sorted(&mut events, 2).await,
        vec![
            Some(Event::StartRemoved(SessionStartRemoved {
                task_id: "task-p1".to_string(),
                daemon_instance_id: PEER.to_string(),
            })),
            Some(Event::Upsert(a_session("p-9", PEER, "active"))),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_peer_holding_a_running_start_is_asked_again_at_the_pacing_floor() {
    // Given a peer whose start runs, with a log line that does not change
    let peer = AStartingPeer::holding(
        vec![],
        vec![a_peers_start(
            "task-p1",
            SessionStartState::SessionStartRunning,
            "Cloning repository",
        )],
    );
    let feed = a_feed_with_a_starting_peer(&peer);
    let mut tab = feed.watch(true, true);
    let _snapshot = next_event(&mut tab).await;

    // When almost three minutes pass
    tokio::time::sleep(Duration::from_secs(170)).await;

    // Then it is asked every fifteen seconds, not stretched as an unchanged peer would be
    assert_eq!(peer.seconds_between_asks(), vec![15; 11]);
}

#[tokio::test(start_paused = true)]
async fn a_peers_starts_are_removed_when_the_peer_becomes_unreachable() {
    // Given a watcher whose snapshot holds a start running on the peer
    let peer = AStartingPeer::holding(
        vec![],
        vec![a_peers_start(
            "task-p1",
            SessionStartState::SessionStartRunning,
            "Cloning repository",
        )],
    );
    let feed = a_feed_with_a_starting_peer(&peer);
    let mut events = feed.watch(true, true);
    let _snapshot = next_event(&mut events).await;

    // When the peer stops answering
    peer.becomes_unreachable("connection refused");
    tokio::time::sleep(FeedPacing::default().peer_first + Duration::from_secs(1)).await;

    // Then its start goes, and the peer is named unreachable
    assert_eq!(
        next_events_sorted(&mut events, 2).await,
        vec![
            Some(Event::StartRemoved(SessionStartRemoved {
                task_id: "task-p1".to_string(),
                daemon_instance_id: PEER.to_string(),
            })),
            Some(Event::Unreachable(UnreachableSessionHosts {
                hosts: vec![UnreachableSessionHost {
                    daemon_instance_id: PEER.to_string(),
                    reason: "connection refused".to_string(),
                }],
            })),
        ]
    );
}
