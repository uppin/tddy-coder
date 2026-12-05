//! One shared, pushed session list per OS user: what `WatchSessions` streams.
//!
//! The sessions drawer used to poll `ListSessions` every two seconds per open tab, and each poll
//! scanned every session directory on the blocking pool and re-asked every peer daemon (71k calls in
//! 51 h of the 2026-12-04 Desktop log). A feed lists this host once per change — a session
//! notification or a sessions-directory change calls [`SessionListFeed::nudge`] — or on a slow
//! fallback, and lists each peer on its own pacing (15 s, stretching to 60 s while the peer's
//! answer does not change). Every watcher shares those listings: ten tabs cost what one does.

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::stream::Stream;
use tddy_rpc::Status;
use tddy_service::proto::session::session_list_event::Event;
use tddy_service::proto::session::{
    SessionEntry, SessionListEvent, SessionListSnapshot, SessionRemoved, UnreachableSessionHost,
    UnreachableSessionHosts,
};
use tokio::sync::{broadcast, Notify};

/// This host's sessions for the feed's user.
#[async_trait::async_trait]
pub trait SessionLister: Send + Sync {
    async fn list_own(&self) -> Result<Vec<SessionEntry>, Status>;
}

/// The other connected daemons, and what each lists for the feed's user.
#[async_trait::async_trait]
pub trait PeerSessionLister: Send + Sync {
    /// The peers to list right now (every eligible daemon but this one).
    fn peers(&self) -> Vec<String>;
    /// `peer`'s own sessions, or why it did not answer.
    async fn list_peer(&self, peer: &str) -> Result<Vec<SessionEntry>, String>;
}

/// How often a feed lists, absent a nudge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeedPacing {
    /// This host is re-listed at least this often even when nothing nudged it.
    pub own_fallback: Duration,
    /// A peer is listed this often while its answer keeps changing…
    pub peer_first: Duration,
    /// …and its interval doubles per unchanged answer up to this.
    pub peer_max: Duration,
}

impl Default for FeedPacing {
    fn default() -> Self {
        Self {
            own_fallback: Duration::from_secs(30),
            peer_first: Duration::from_secs(15),
            peer_max: Duration::from_secs(60),
        }
    }
}

/// The events of one watch: a snapshot, then changes.
pub type SessionListEvents = Pin<Box<dyn Stream<Item = SessionListEvent> + Send>>;

/// A change event, and whether it came from a peer (so peerless watchers skip it).
type BroadcastItem = (SessionListEvent, bool);

#[derive(Default)]
struct FeedState {
    own: Vec<SessionEntry>,
    peer_groups: Vec<(String, Vec<SessionEntry>)>,
    unreachable: Vec<UnreachableSessionHost>,
    initialized: bool,
    peers_initialized: bool,
}

#[derive(Default)]
struct Lifecycle {
    task: Option<tokio::task::JoinHandle<()>>,
    watchers: usize,
    peer_watchers: usize,
}

struct PeerPacingState {
    next_due: tokio::time::Instant,
    interval: Duration,
}

/// One user's shared session list.
pub struct SessionListFeed {
    own: Arc<dyn SessionLister>,
    peers: Arc<dyn PeerSessionLister>,
    pacing: FeedPacing,
    state: Mutex<FeedState>,
    lifecycle: Mutex<Lifecycle>,
    tx: broadcast::Sender<BroadcastItem>,
    nudge_notify: Notify,
    ready_notify: Notify,
}

impl SessionListFeed {
    #[must_use]
    pub fn new(
        own: Arc<dyn SessionLister>,
        peers: Arc<dyn PeerSessionLister>,
        pacing: FeedPacing,
    ) -> Arc<Self> {
        let (tx, _) = broadcast::channel(256);
        Arc::new(Self {
            own,
            peers,
            pacing,
            state: Mutex::new(FeedState::default()),
            lifecycle: Mutex::new(Lifecycle::default()),
            tx,
            nudge_notify: Notify::new(),
            ready_notify: Notify::new(),
        })
    }

    /// Re-list this host now: a session notification arrived or the sessions directory changed.
    pub fn nudge(&self) {
        self.nudge_notify.notify_one();
    }

    fn ready_for(&self, include_peers: bool) -> bool {
        let state = self.state.lock().unwrap();
        if !state.initialized {
            return false;
        }
        if !include_peers || state.peers_initialized {
            return true;
        }
        self.peers.peers().is_empty()
    }

    fn peer_watcher_count(&self) -> usize {
        self.lifecycle.lock().unwrap().peer_watchers
    }

    fn ensure_task(self: &Arc<Self>) {
        let mut lifecycle = self.lifecycle.lock().unwrap();
        if lifecycle.task.is_some() {
            return;
        }
        self.state.lock().unwrap().initialized = false;
        let feed = Arc::clone(self);
        lifecycle.task = Some(tokio::spawn(async move {
            listing_task(feed).await;
        }));
    }

    fn abort_task(&self) {
        let handle = self.lifecycle.lock().unwrap().task.take();
        if let Some(handle) = handle {
            handle.abort();
        }
    }

    /// Follow the list: first a `snapshot` (with `include_peers`, peers' sessions merged in and the
    /// unreachable ones named), then an `upsert` per session that appears or changes, a `removed` per
    /// session that goes, and `unreachable` whenever the set of silent peers changes.
    pub fn watch(self: &Arc<Self>, include_peers: bool) -> SessionListEvents {
        let rx = self.tx.subscribe();
        let peer_was_wanted = self.peer_watcher_count() > 0;
        {
            let mut lifecycle = self.lifecycle.lock().unwrap();
            lifecycle.watchers += 1;
            if include_peers {
                lifecycle.peer_watchers += 1;
            }
        }
        let had_task = self.lifecycle.lock().unwrap().task.is_some();
        self.ensure_task();
        if include_peers && !peer_was_wanted && had_task {
            // Wake a running task so it lists peers now instead of at the fallback.
            self.nudge_notify.notify_one();
        }
        let guard = WatcherGuard {
            feed: Arc::clone(self),
            include_peers,
        };
        let initial = WatchState {
            feed: Arc::clone(self),
            rx,
            include_peers,
            phase: WatchPhase::NeedSnapshot,
            _guard: guard,
        };
        Box::pin(futures_util::stream::unfold(initial, |state| async move {
            watch_step(state).await
        }))
    }
}

impl Drop for SessionListFeed {
    fn drop(&mut self) {
        if let Some(handle) = self.lifecycle.get_mut().unwrap().task.take() {
            handle.abort();
        }
    }
}

struct WatcherGuard {
    feed: Arc<SessionListFeed>,
    include_peers: bool,
}

impl Drop for WatcherGuard {
    fn drop(&mut self) {
        let last = {
            let mut lifecycle = self.feed.lifecycle.lock().unwrap();
            lifecycle.watchers = lifecycle.watchers.saturating_sub(1);
            if self.include_peers {
                lifecycle.peer_watchers = lifecycle.peer_watchers.saturating_sub(1);
            }
            lifecycle.watchers == 0
        };
        if last {
            self.feed.abort_task();
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WatchPhase {
    NeedSnapshot,
    Forwarding,
}

struct WatchState {
    feed: Arc<SessionListFeed>,
    rx: broadcast::Receiver<BroadcastItem>,
    include_peers: bool,
    phase: WatchPhase,
    _guard: WatcherGuard,
}

fn drain(rx: &mut broadcast::Receiver<BroadcastItem>) {
    loop {
        match rx.try_recv() {
            Ok(_) => {}
            Err(broadcast::error::TryRecvError::Empty)
            | Err(broadcast::error::TryRecvError::Closed) => break,
            Err(broadcast::error::TryRecvError::Lagged(_)) => break,
        }
    }
}

fn snapshot_and_drain(
    feed: &SessionListFeed,
    include_peers: bool,
    rx: &mut broadcast::Receiver<BroadcastItem>,
) -> SessionListEvent {
    // Hold the state lock across snapshot + drain so no listing update
    // interleaves between the snapshot and the backlog drop.
    let state = feed.state.lock().unwrap();
    let mut sessions = state.own.clone();
    let mut unreachable_hosts = Vec::new();
    if include_peers {
        for (_, entries) in &state.peer_groups {
            sessions.extend(entries.iter().cloned());
        }
        unreachable_hosts = state.unreachable.clone();
    }
    let event = SessionListEvent {
        event: Some(Event::Snapshot(SessionListSnapshot {
            sessions,
            unreachable_hosts,
        })),
    };
    drain(rx);
    event
}

async fn watch_step(mut state: WatchState) -> Option<(SessionListEvent, WatchState)> {
    if state.phase == WatchPhase::NeedSnapshot {
        // Wait for the initial listing so the snapshot reflects it.
        loop {
            if state.feed.ready_for(state.include_peers) {
                break;
            }
            let notified = state.feed.ready_notify.notified();
            tokio::pin!(notified);
            let _ = notified.as_mut().enable();
            if state.feed.ready_for(state.include_peers) {
                break;
            }
            notified.await;
        }
        let event = snapshot_and_drain(&state.feed, state.include_peers, &mut state.rx);
        state.phase = WatchPhase::Forwarding;
        return Some((event, state));
    }
    loop {
        match state.rx.recv().await {
            Ok((event, is_peer)) => {
                if is_peer && !state.include_peers {
                    continue;
                }
                return Some((event, state));
            }
            Err(broadcast::error::RecvError::Lagged(_)) => {
                let event = snapshot_and_drain(&state.feed, state.include_peers, &mut state.rx);
                return Some((event, state));
            }
            Err(broadcast::error::RecvError::Closed) => return None,
        }
    }
}

fn key(entry: &SessionEntry) -> (String, String) {
    (entry.daemon_instance_id.clone(), entry.session_id.clone())
}

fn diff_events(old: &[SessionEntry], new: &[SessionEntry], is_peer: bool) -> Vec<BroadcastItem> {
    let old_map: HashMap<(String, String), &SessionEntry> =
        old.iter().map(|e| (key(e), e)).collect();
    let new_keys: std::collections::HashSet<(String, String)> = new.iter().map(key).collect();
    let mut events = Vec::new();
    for entry in new {
        match old_map.get(&key(entry)) {
            Some(prev) if *prev == entry => {}
            _ => events.push((
                SessionListEvent {
                    event: Some(Event::Upsert(entry.clone())),
                },
                is_peer,
            )),
        }
    }
    for entry in old {
        if !new_keys.contains(&key(entry)) {
            events.push((
                SessionListEvent {
                    event: Some(Event::Removed(SessionRemoved {
                        session_id: entry.session_id.clone(),
                        daemon_instance_id: entry.daemon_instance_id.clone(),
                    })),
                },
                is_peer,
            ));
        }
    }
    events
}

fn send_all(feed: &SessionListFeed, events: Vec<BroadcastItem>) {
    for item in events {
        let _ = feed.tx.send(item);
    }
}

async fn list_own(feed: &Arc<SessionListFeed>) {
    if let Ok(new) = feed.own.list_own().await {
        let mut state = feed.state.lock().unwrap();
        let events = diff_events(&state.own, &new, false);
        state.own = new;
        // Broadcast while holding the lock so a snapshot cannot
        // interleave between the state update and its events.
        send_all(feed, events);
    }
}

fn peer_entries(state: &FeedState, peer: &str) -> Vec<SessionEntry> {
    state
        .peer_groups
        .iter()
        .find(|(id, _)| id == peer)
        .map(|(_, entries)| entries.clone())
        .unwrap_or_default()
}

fn set_peer_entries(state: &mut FeedState, peer: &str, entries: Vec<SessionEntry>) {
    if let Some((_, slot)) = state.peer_groups.iter_mut().find(|(id, _)| id == peer) {
        *slot = entries;
    } else {
        state.peer_groups.push((peer.to_string(), entries));
    }
}

/// List one peer once. Returns whether its sessions changed.
async fn list_peer(feed: &Arc<SessionListFeed>, peer: &str) -> PeerOutcome {
    match feed.peers.list_peer(peer).await {
        Ok(new) => {
            let mut state = feed.state.lock().unwrap();
            let old = peer_entries(&state, peer);
            let changed = old != new;
            let mut events = diff_events(&old, &new, true);
            set_peer_entries(&mut state, peer, new);
            if let Some(pos) = state
                .unreachable
                .iter()
                .position(|h| h.daemon_instance_id == peer)
            {
                state.unreachable.remove(pos);
                events.push((
                    SessionListEvent {
                        event: Some(Event::Unreachable(UnreachableSessionHosts {
                            hosts: state.unreachable.clone(),
                        })),
                    },
                    true,
                ));
            }
            send_all(feed, events);
            PeerOutcome::Answered { changed }
        }
        Err(reason) => {
            let mut state = feed.state.lock().unwrap();
            let already = state
                .unreachable
                .iter()
                .any(|h| h.daemon_instance_id == peer);
            if !already {
                state.unreachable.push(UnreachableSessionHost {
                    daemon_instance_id: peer.to_string(),
                    reason,
                });
                let hosts = state.unreachable.clone();
                send_all(
                    feed,
                    vec![(
                        SessionListEvent {
                            event: Some(Event::Unreachable(UnreachableSessionHosts { hosts })),
                        },
                        true,
                    )],
                );
            }
            PeerOutcome::Failed
        }
    }
}

enum PeerOutcome {
    Answered { changed: bool },
    Failed,
}

async fn listing_task(feed: Arc<SessionListFeed>) {
    let pacing = feed.pacing;
    let mut peer_pacing: HashMap<String, PeerPacingState> = HashMap::new();

    // Initial listing: own, then peers while a watcher wants them.
    list_own(&feed).await;
    if feed.peer_watcher_count() > 0 {
        for peer in feed.peers.peers() {
            let _ = list_peer(&feed, &peer).await;
            peer_pacing.insert(
                peer,
                PeerPacingState {
                    next_due: tokio::time::Instant::now() + pacing.peer_first,
                    interval: pacing.peer_first,
                },
            );
        }
        feed.state.lock().unwrap().peers_initialized = true;
    }
    {
        let mut state = feed.state.lock().unwrap();
        state.initialized = true;
    }
    feed.ready_notify.notify_waiters();

    let mut own_deadline = tokio::time::Instant::now() + pacing.own_fallback;
    loop {
        // Next peer due, if peers are wanted right now.
        let peer_due = if feed.peer_watcher_count() > 0 {
            let now = tokio::time::Instant::now();
            let mut earliest: Option<tokio::time::Instant> = None;
            for peer in feed.peers.peers() {
                let due = peer_pacing.get(&peer).map(|p| p.next_due).unwrap_or(now);
                earliest = Some(earliest.map_or(due, |e: tokio::time::Instant| e.min(due)));
            }
            earliest
        } else {
            None
        };
        let peer_sleep = tokio::time::sleep_until(peer_due.unwrap_or(own_deadline));
        tokio::pin!(peer_sleep);
        let own_sleep = tokio::time::sleep_until(own_deadline);
        tokio::pin!(own_sleep);
        tokio::select! {
            _ = feed.nudge_notify.notified() => {
                list_own(&feed).await;
                own_deadline = tokio::time::Instant::now() + pacing.own_fallback;
            }
            _ = &mut own_sleep => {
                list_own(&feed).await;
                own_deadline = tokio::time::Instant::now() + pacing.own_fallback;
            }
            _ = &mut peer_sleep, if peer_due.is_some() => {}
        }
        // List every due peer (a wake may also make a new peer due).
        if feed.peer_watcher_count() > 0 {
            let now = tokio::time::Instant::now();
            for peer in feed.peers.peers() {
                let due = peer_pacing
                    .get(&peer)
                    .map(|p| p.next_due <= now)
                    .unwrap_or(true);
                if !due {
                    continue;
                }
                let outcome = list_peer(&feed, &peer).await;
                let now = tokio::time::Instant::now();
                let entry = peer_pacing.entry(peer).or_insert(PeerPacingState {
                    next_due: now + pacing.peer_first,
                    interval: pacing.peer_first,
                });
                match outcome {
                    PeerOutcome::Answered { changed: true } => {
                        entry.interval = pacing.peer_first;
                    }
                    PeerOutcome::Answered { changed: false } => {
                        entry.interval = (entry.interval * 2).min(pacing.peer_max);
                    }
                    // A failed answer keeps its pacing.
                    PeerOutcome::Failed => {}
                }
                entry.next_due = now + entry.interval;
            }
            if !feed.state.lock().unwrap().peers_initialized {
                feed.state.lock().unwrap().peers_initialized = true;
                feed.ready_notify.notify_waiters();
            }
        }
    }
}
