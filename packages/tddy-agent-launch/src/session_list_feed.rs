//! One shared, pushed session list per OS user: what `WatchSessions` streams.
//!
//! The sessions drawer used to poll `ListSessions` every two seconds per open tab, and each poll
//! scanned every session directory on the blocking pool and re-asked every peer daemon (71k calls in
//! 51 h of the 2026-12-04 Desktop log). A feed lists this host once per change — a session
//! notification or a sessions-directory change calls [`SessionListFeed::nudge`] — or on a slow
//! fallback, and lists each peer on its own pacing (15 s, stretching to 60 s while the peer's
//! answer does not change). Every watcher shares those listings: ten tabs cost what one does.

use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::session_list_feed_task::listing_task;
use futures_util::stream::Stream;
use tddy_rpc::Status;
use tddy_service::proto::session::session_list_event::Event;
use tddy_service::proto::session::{
    SessionEntry, SessionListEvent, SessionListSnapshot, UnreachableSessionHost,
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
pub(crate) type BroadcastItem = (SessionListEvent, bool);

#[derive(Default)]
pub(crate) struct FeedState {
    pub(crate) own: Vec<SessionEntry>,
    pub(crate) peer_groups: Vec<(String, Vec<SessionEntry>)>,
    pub(crate) unreachable: Vec<UnreachableSessionHost>,
    pub(crate) initialized: bool,
    pub(crate) peers_initialized: bool,
}

#[derive(Default)]
struct Lifecycle {
    task: Option<tokio::task::JoinHandle<()>>,
    watchers: usize,
    peer_watchers: usize,
}

/// One user's shared session list.
pub struct SessionListFeed {
    pub(crate) own: Arc<dyn SessionLister>,
    pub(crate) peers: Arc<dyn PeerSessionLister>,
    pub(crate) pacing: FeedPacing,
    pub(crate) state: Mutex<FeedState>,
    lifecycle: Mutex<Lifecycle>,
    pub(crate) tx: broadcast::Sender<BroadcastItem>,
    pub(crate) nudge_notify: Notify,
    pub(crate) ready_notify: Notify,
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

    pub(crate) fn peer_watcher_count(&self) -> usize {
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
