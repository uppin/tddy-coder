//! One shared, pushed session list per OS user: what `WatchSessions` streams.
//!
//! The sessions drawer used to poll `ListSessions` every two seconds per open tab, and each poll
//! scanned every session directory on the blocking pool and re-asked every peer daemon (71k calls in
//! 51 h of the 2026-12-04 Desktop log). A feed lists this host once per change — a session
//! notification or a sessions-directory change calls [`SessionListFeed::nudge`] — or on a slow
//! fallback, and lists each peer on its own pacing (15 s, stretching to 60 s while the peer's
//! answer does not change). Every watcher shares those listings: ten tabs cost what one does.

use std::pin::Pin;
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::session_list_feed_task::{is_start_event, listing_task};
use futures_util::stream::Stream;
use futures_util::FutureExt as _;
use tddy_rpc::Status;
use tddy_service_interface::proto::session::session_list_event::Event;
use tddy_service_interface::proto::session::{
    SessionEntry, SessionListEvent, SessionListSnapshot, SessionStartEntry, UnreachableSessionHost,
};
use tokio::sync::{broadcast, watch, Notify};

/// This host's sessions for the feed's user.
#[async_trait::async_trait]
pub trait SessionLister: Send + Sync {
    async fn list_own(&self) -> Result<Vec<SessionEntry>, Status>;
}

/// What one peer lists for the feed's user (`#start-tab` 6/8): its own sessions and, when asked,
/// its own starts that have not become sessions yet.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PeerListing {
    pub sessions: Vec<SessionEntry>,
    /// Empty unless the peer was asked with `include_starts`.
    pub starts: Vec<SessionStartEntry>,
}

/// The other connected daemons, and what each lists for the feed's user.
#[async_trait::async_trait]
pub trait PeerSessionLister: Send + Sync {
    /// The peers to list right now (every eligible daemon but this one).
    fn peers(&self) -> Vec<String>;
    /// `peer`'s own sessions, and its own starts when `include_starts` (`#start-tab` 6/8), or why it
    /// did not answer.
    async fn list_peer(&self, peer: &str, include_starts: bool) -> Result<PeerListing, String>;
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

/// The events of one watch: a snapshot, then changes. A stream that can no longer vouch for
/// the list it pushed — its listing task died, or the listing keeps failing — ends with the
/// error that says so, so a watcher is never left on a quiet stream.
pub type SessionListEvents = Pin<Box<dyn Stream<Item = Result<SessionListEvent, Status>> + Send>>;

/// A change event, and whether it came from a peer (so peerless watchers skip it).
pub(crate) type BroadcastItem = (SessionListEvent, bool);

#[derive(Default)]
pub(crate) struct FeedState {
    pub(crate) own: Vec<SessionEntry>,
    pub(crate) starts: Vec<SessionStartEntry>,
    pub(crate) peer_groups: Vec<(String, Vec<SessionEntry>)>,
    pub(crate) peer_starts: Vec<(String, Vec<SessionStartEntry>)>,
    pub(crate) unreachable: Vec<UnreachableSessionHost>,
    pub(crate) initialized: bool,
    pub(crate) peers_initialized: bool,
}

#[derive(Default)]
struct Lifecycle {
    task: Option<tokio::task::JoinHandle<()>>,
    watchers: usize,
    peer_watchers: usize,
    start_watchers: usize,
}

/// The feed's mutexes hold replaceable state — a snapshot, counters, a reason — not
/// invariants: a panic while one was held must not poison every later user into silence.
pub(crate) fn feed_lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// What a caught panic carried, as far as it can be said.
fn panic_reason(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_string()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "no message".to_string()
    }
}

/// One user's shared session list.
pub struct SessionListFeed {
    pub(crate) own: Arc<dyn SessionLister>,
    /// This host's starts for the feed's user (`#start-tab` 3/8); `None` lists none.
    pub(crate) starts: Option<Arc<dyn crate::session_list_starts::StartLister>>,
    pub(crate) peers: Arc<dyn PeerSessionLister>,
    pub(crate) pacing: FeedPacing,
    pub(crate) state: Mutex<FeedState>,
    lifecycle: Mutex<Lifecycle>,
    pub(crate) tx: broadcast::Sender<BroadcastItem>,
    pub(crate) nudge_notify: Notify,
    pub(crate) ready_notify: Notify,
    /// Bumped after every listing of this host that succeeded: a watch opened mid-life
    /// snapshots only a listing made after it attached, never the previous one's answer.
    pub(crate) listing_generation: watch::Sender<u64>,
    /// Consecutive failed listings of this host; two in a row break the feed's watchers.
    pub(crate) own_listing_failures: AtomicUsize,
    /// Why the feed can no longer vouch for the list it pushed, `None` while it can.
    broken: Mutex<Option<String>>,
    /// Wakes every watcher's stream when `broken` is set.
    broken_notify: Notify,
}

impl SessionListFeed {
    #[must_use]
    pub fn new(
        own: Arc<dyn SessionLister>,
        peers: Arc<dyn PeerSessionLister>,
        pacing: FeedPacing,
    ) -> Arc<Self> {
        let (tx, _) = broadcast::channel(256);
        let (listing_generation, _) = watch::channel(0_u64);
        Arc::new(Self {
            own,
            starts: None,
            peers,
            pacing,
            state: Mutex::new(FeedState::default()),
            lifecycle: Mutex::new(Lifecycle::default()),
            tx,
            nudge_notify: Notify::new(),
            ready_notify: Notify::new(),
            listing_generation,
            own_listing_failures: AtomicUsize::new(0),
            broken: Mutex::new(None),
            broken_notify: Notify::new(),
        })
    }

    /// [`Self::new`], also listing this host's starts for watchers that ask (`#start-tab` 3/8).
    #[must_use]
    pub fn new_with_starts(
        own: Arc<dyn SessionLister>,
        starts: Arc<dyn crate::session_list_starts::StartLister>,
        peers: Arc<dyn PeerSessionLister>,
        pacing: FeedPacing,
    ) -> Arc<Self> {
        let feed = Self::new(own, peers, pacing);
        let mut feed = Arc::try_unwrap(feed).unwrap_or_else(|_| panic!("a new feed is unshared"));
        feed.starts = Some(starts);
        Arc::new(feed)
    }

    /// Re-list this host now: a session notification arrived or the sessions directory changed.
    pub fn nudge(&self) {
        self.nudge_notify.notify_one();
    }

    fn ready_for(&self, include_peers: bool) -> bool {
        let state = feed_lock(&self.state);
        if !state.initialized {
            return false;
        }
        if !include_peers || state.peers_initialized {
            return true;
        }
        self.peers.peers().is_empty()
    }

    pub(crate) fn peer_watcher_count(&self) -> usize {
        feed_lock(&self.lifecycle).peer_watchers
    }

    pub(crate) fn start_watcher_count(&self) -> usize {
        feed_lock(&self.lifecycle).start_watchers
    }

    /// Attach a watcher: count it, and serve it from a live listing task — replacing one
    /// that already finished, so a task's death never outlives its replacement. Returns
    /// whether the task was freshly spawned.
    fn attach(self: &Arc<Self>, include_peers: bool, include_starts: bool) -> bool {
        let mut lifecycle = feed_lock(&self.lifecycle);
        lifecycle.watchers += 1;
        if include_peers {
            lifecycle.peer_watchers += 1;
        }
        if include_starts {
            lifecycle.start_watchers += 1;
        }
        if !lifecycle
            .task
            .as_ref()
            .is_none_or(|task| task.is_finished())
        {
            return false;
        }
        lifecycle.task = None;
        feed_lock(&self.state).initialized = false;
        self.clear_broken();
        let task_feed = Arc::clone(self);
        lifecycle.task = Some(tokio::spawn(async move {
            // A task that dies must not leave its watchers on a quiet stream: the panic is
            // caught here, where the feed owns the stream, and every watcher's stream ends
            // with the reason. The next watch replaces the dead task.
            let outcome = std::panic::AssertUnwindSafe(listing_task(task_feed.clone()))
                .catch_unwind()
                .await;
            if let Err(panic) = outcome {
                task_feed.break_watchers(&format!(
                    "the WatchSessions feed's listing task panicked: {}",
                    panic_reason(panic.as_ref())
                ));
            }
        }));
        true
    }

    /// The last watcher has left: take the task to abort — atomically with the count, so a
    /// watcher that attaches as the last one leaves is never attached to a task about to be
    /// aborted, and the abort never kills a task a newer watcher was served.
    fn release_watcher(
        &self,
        include_peers: bool,
        include_starts: bool,
    ) -> Option<tokio::task::JoinHandle<()>> {
        let mut lifecycle = feed_lock(&self.lifecycle);
        lifecycle.watchers = lifecycle.watchers.saturating_sub(1);
        if include_peers {
            lifecycle.peer_watchers = lifecycle.peer_watchers.saturating_sub(1);
        }
        if include_starts {
            lifecycle.start_watchers = lifecycle.start_watchers.saturating_sub(1);
        }
        if lifecycle.watchers == 0 {
            lifecycle.task.take()
        } else {
            None
        }
    }

    /// Why the feed can no longer vouch for the list it pushed, `None` while it can.
    fn broken_reason(&self) -> Option<String> {
        feed_lock(&self.broken).clone()
    }

    /// Break every watcher's stream with `reason`: the list the feed pushed can no longer
    /// be trusted, and a quiet stream that says nothing would stand still instead.
    pub(crate) fn break_watchers(&self, reason: &str) {
        {
            let mut broken = feed_lock(&self.broken);
            if broken.is_some() {
                return;
            }
            *broken = Some(reason.to_string());
        }
        self.broken_notify.notify_waiters();
    }

    /// The feed lists again: its watchers may trust the next snapshot.
    pub(crate) fn clear_broken(&self) {
        *feed_lock(&self.broken) = None;
    }

    /// Follow the list: first a `snapshot` (with `include_peers`, peers' sessions merged in and the
    /// unreachable ones named), then an `upsert` per session that appears or changes, a `removed` per
    /// session that goes, and `unreachable` whenever the set of silent peers changes. The stream
    /// ends with an error when the feed can no longer vouch for the list it pushed.
    ///
    /// With `include_starts` (`#start-tab` 3/8), the snapshot also carries this host's starts still
    /// becoming sessions, with a `start_upsert` / `start_removed` per change; without it, none.
    pub fn watch(self: &Arc<Self>, include_peers: bool, include_starts: bool) -> SessionListEvents {
        let rx = self.tx.subscribe();
        let mut listing_generation = self.listing_generation.subscribe();
        // The generation this watch attached at: its snapshot must be a listing made after
        // that, never the previous listing's answer.
        let attach_generation = *listing_generation.borrow_and_update();
        let task_was_spawned = self.attach(include_peers, include_starts);
        if !task_was_spawned {
            // A watch opened on a live feed is a repair or a fresh subscriber: it wants the
            // host's current answer, so the feed re-lists — one ask coalesces with every
            // other ask, and the wake also lists peers for a watcher that now wants them.
            self.nudge_notify.notify_one();
        }
        let guard = WatcherGuard {
            feed: Arc::clone(self),
            include_peers,
            include_starts,
        };
        let initial = WatchState {
            feed: Arc::clone(self),
            rx,
            listing_generation,
            attach_generation,
            include_peers,
            include_starts,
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
        let lifecycle = feed_lock(&self.lifecycle);
        if let Some(task) = lifecycle.task.as_ref() {
            task.abort();
        }
    }
}

struct WatcherGuard {
    feed: Arc<SessionListFeed>,
    include_peers: bool,
    include_starts: bool,
}

impl Drop for WatcherGuard {
    fn drop(&mut self) {
        if let Some(task) = self
            .feed
            .release_watcher(self.include_peers, self.include_starts)
        {
            task.abort();
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WatchPhase {
    NeedSnapshot,
    Forwarding,
    /// The feed said why it can no longer vouch for its list: the error has been yielded;
    /// the stream ends.
    Broken,
}

struct WatchState {
    feed: Arc<SessionListFeed>,
    rx: broadcast::Receiver<BroadcastItem>,
    listing_generation: watch::Receiver<u64>,
    attach_generation: u64,
    include_peers: bool,
    include_starts: bool,
    phase: WatchPhase,
    _guard: WatcherGuard,
}

fn drain(rx: &mut broadcast::Receiver<BroadcastItem>) {
    loop {
        match rx.try_recv() {
            Ok(_) => {}
            Err(broadcast::error::TryRecvError::Empty)
            | Err(broadcast::error::TryRecvError::Closed) => break,
            // A lagged subscription's retained backlog is older than the snapshot this
            // drain guards: keep draining past the lag notice until the queue is empty,
            // so nothing stale replays after the snapshot.
            Err(broadcast::error::TryRecvError::Lagged(_)) => {}
        }
    }
}

fn snapshot_and_drain(
    feed: &SessionListFeed,
    include_peers: bool,
    include_starts: bool,
    rx: &mut broadcast::Receiver<BroadcastItem>,
) -> SessionListEvent {
    // Hold the state lock across snapshot + drain so no listing update
    // interleaves between the snapshot and the backlog drop.
    let state = feed_lock(&feed.state);
    let mut sessions = state.own.clone();
    let mut starts = state.starts.clone();
    let mut unreachable_hosts = Vec::new();
    if include_peers {
        for (_, entries) in &state.peer_groups {
            sessions.extend(entries.iter().cloned());
        }
        for (_, entries) in &state.peer_starts {
            starts.extend(entries.iter().cloned());
        }
        unreachable_hosts = state.unreachable.clone();
    }
    let event = SessionListEvent {
        event: Some(Event::Snapshot(SessionListSnapshot {
            sessions,
            unreachable_hosts,
            starts: if include_starts { starts } else { Vec::new() },
        })),
    };
    drain(rx);
    event
}

async fn watch_step(
    mut state: WatchState,
) -> Option<(Result<SessionListEvent, Status>, WatchState)> {
    if state.phase == WatchPhase::Broken {
        return None;
    }
    if state.phase == WatchPhase::NeedSnapshot {
        // Wait for a listing made after this watch attached, so the snapshot reflects it —
        // a watch opened mid-life is a repair, and must not re-serve the previous listing.
        match wait_for_a_listing(
            &state.feed,
            &mut state.listing_generation,
            state.include_peers,
            state.attach_generation,
        )
        .await
        {
            ListingWait::Ready => {}
            ListingWait::Broken => {
                let reason = state
                    .feed
                    .broken_reason()
                    .expect("the wait ended because the feed broke");
                return break_with(state, reason);
            }
        }
        let event = snapshot_and_drain(
            &state.feed,
            state.include_peers,
            state.include_starts,
            &mut state.rx,
        );
        state.phase = WatchPhase::Forwarding;
        return Some((Ok(event), state));
    }
    loop {
        if let Some(reason) = state.feed.broken_reason() {
            return break_with(state, reason);
        }
        match wait_for_an_event_or_a_break(&state.feed, &mut state.rx).await {
            EventWait::Item(item) => {
                let (event, is_peer) = *item;
                if is_peer && !state.include_peers {
                    continue;
                }
                if !state.include_starts && is_start_event(&event) {
                    continue;
                }
                return Some((Ok(event), state));
            }
            // A subscription that lagged the broadcast recovers by snapshot: the state it
            // reflects is newer than every event the watcher missed.
            EventWait::Lagged => {
                let event = snapshot_and_drain(
                    &state.feed,
                    state.include_peers,
                    state.include_starts,
                    &mut state.rx,
                );
                return Some((Ok(event), state));
            }
            EventWait::Closed => return None,
            EventWait::Broken => {}
        }
    }
}

/// Whether a listing newer than this watch's attach has completed, so its snapshot is due.
fn snapshot_is_due(
    feed: &SessionListFeed,
    listing_generation: &watch::Receiver<u64>,
    include_peers: bool,
    attach_generation: u64,
) -> bool {
    // Bind the generation before anything else: a `borrow()` held across the rest of the
    // expression would hold the watch's read lock under the state lock `ready_for` takes.
    let listed = *listing_generation.borrow();
    listed > attach_generation && feed.ready_for(include_peers)
}

/// What waiting for the feed's next listing concluded.
enum ListingWait {
    /// A listing made after the watch attached is ready to be snapshotted.
    Ready,
    /// The feed broke while the watch waited for its listing.
    Broken,
}

/// Wait for a listing newer than `attach_generation` — or for the feed to break, which
/// ends the wait so the watcher's stream can carry the reason instead of waiting forever.
///
/// Every wakeup is enabled before its condition is re-checked, so a notify fired between
/// the checks and the await cannot be lost.
async fn wait_for_a_listing(
    feed: &SessionListFeed,
    listing_generation: &mut watch::Receiver<u64>,
    include_peers: bool,
    attach_generation: u64,
) -> ListingWait {
    loop {
        if feed.broken_reason().is_some() {
            return ListingWait::Broken;
        }
        if snapshot_is_due(feed, listing_generation, include_peers, attach_generation) {
            return ListingWait::Ready;
        }
        let ready = feed.ready_notify.notified();
        tokio::pin!(ready);
        let broken = feed.broken_notify.notified();
        tokio::pin!(broken);
        let _ = ready.as_mut().enable();
        let _ = broken.as_mut().enable();
        // `changed()` needs no enable — the channel remembers the version, so a listing
        // that completes before this poll resolves the wait at once — and it is awaited
        // through a clone so the receiver itself stays free for the re-checks below.
        let mut listed = listing_generation.clone();
        let listed_changed = listed.changed();
        tokio::pin!(listed_changed);
        if feed.broken_reason().is_some() {
            return ListingWait::Broken;
        }
        if snapshot_is_due(feed, listing_generation, include_peers, attach_generation) {
            return ListingWait::Ready;
        }
        tokio::select! {
            _ = &mut ready => {}
            _ = &mut listed_changed => {}
            _ = &mut broken => {}
        }
    }
}

/// What waiting for the feed's next broadcast concluded.
enum EventWait {
    /// The next broadcast, boxed: an event is far larger than the other outcomes.
    Item(Box<BroadcastItem>),
    Lagged,
    Closed,
    Broken,
}

/// Wait for the feed's next broadcast — or for the feed to break, which ends the wait so
/// the watcher's stream can carry the reason instead of waiting forever on a dead feed.
async fn wait_for_an_event_or_a_break(
    feed: &SessionListFeed,
    rx: &mut broadcast::Receiver<BroadcastItem>,
) -> EventWait {
    let broken = feed.broken_notify.notified();
    tokio::pin!(broken);
    let _ = broken.as_mut().enable();
    if feed.broken_reason().is_some() {
        return EventWait::Broken;
    }
    tokio::select! {
        item = rx.recv() => match item {
            Ok(item) => EventWait::Item(Box::new(item)),
            Err(broadcast::error::RecvError::Lagged(_)) => EventWait::Lagged,
            Err(broadcast::error::RecvError::Closed) => EventWait::Closed,
        },
        _ = &mut broken => EventWait::Broken,
    }
}

/// End the watch's stream with the reason the feed can no longer vouch for its list.
fn break_with(
    mut state: WatchState,
    reason: String,
) -> Option<(Result<SessionListEvent, Status>, WatchState)> {
    state.phase = WatchPhase::Broken;
    Some((Err(Status::internal(reason)), state))
}

#[cfg(test)]
mod tests {
    //! The races and silences a shared feed must never produce, reproduced at the
    //! internals they live in. The behavioral acceptance of the feed lives in
    //! `tests/session_list_feed_acceptance.rs`.

    use super::*;
    use futures_util::StreamExt as _;
    use tddy_service_interface::proto::session::SessionListSnapshot;

    const THIS_HOST: &str = "mac-studio";

    fn a_session(session_id: &str, status: &str) -> SessionEntry {
        SessionEntry {
            session_id: session_id.to_string(),
            daemon_instance_id: THIS_HOST.to_string(),
            status: status.to_string(),
            ..SessionEntry::default()
        }
    }

    /// This host's sessions, held by the test and listed on demand.
    #[derive(Default)]
    struct HeldSessions(Mutex<Vec<SessionEntry>>);

    impl HeldSessions {
        fn now_holds(&self, sessions: Vec<SessionEntry>) {
            *self.0.lock().unwrap() = sessions;
        }
    }

    #[async_trait::async_trait]
    impl SessionLister for HeldSessions {
        async fn list_own(&self) -> Result<Vec<SessionEntry>, Status> {
            Ok(self.0.lock().unwrap().clone())
        }
    }

    /// A peer set that names no peer: the feed's peer half stays out of these tests.
    struct NoPeers;

    #[async_trait::async_trait]
    impl PeerSessionLister for NoPeers {
        fn peers(&self) -> Vec<String> {
            Vec::new()
        }
        async fn list_peer(
            &self,
            _peer: &str,
            _include_starts: bool,
        ) -> Result<PeerListing, String> {
            Ok(PeerListing::default())
        }
    }

    fn a_feed(sessions: Arc<HeldSessions>) -> Arc<SessionListFeed> {
        SessionListFeed::new(
            sessions as Arc<dyn SessionLister>,
            Arc::new(NoPeers),
            FeedPacing::default(),
        )
    }

    type NextEvent = Option<Result<Event, String>>;

    /// The next event, or the error that ended the stream — flattened for `assert_eq!`.
    async fn next_event(events: &mut SessionListEvents) -> NextEvent {
        tokio::time::timeout(Duration::from_secs(1), events.next())
            .await
            .ok()
            .flatten()
            .map(|outcome| {
                outcome
                    .map_err(|status| status.message().to_string())
                    .and_then(|event| {
                        event
                            .event
                            .ok_or_else(|| "an event without a kind".to_string())
                    })
            })
    }

    fn a_snapshot_of(sessions: Vec<SessionEntry>) -> Event {
        Event::Snapshot(SessionListSnapshot {
            sessions,
            unreachable_hosts: Vec::new(),
            starts: Vec::new(),
        })
    }

    #[tokio::test(start_paused = true)]
    async fn a_watcher_that_attaches_while_the_last_watcher_leaves_keeps_a_live_feed() {
        // Given a feed with one watcher on it, whose listing task is running
        let this_host = Arc::new(HeldSessions::default());
        let feed = a_feed(Arc::clone(&this_host));
        let mut leaving = feed.watch(false, false);
        assert_eq!(
            next_event(&mut leaving).await,
            Some(Ok(a_snapshot_of(vec![])))
        );

        // When the last watcher departs — its guard takes the task in the same breath as
        // the count, so no other lock acquisition can slip between them — and a replacement
        // watcher attaches before the abort lands, as the drawer's repair (a closed watch
        // reopened at once) orders them
        let taken = feed.release_watcher(false, false);
        let mut replacement = feed.watch(false, false);
        drop(taken);

        // Then the replacement's feed is still alive: its snapshot answers, and the
        // next change reaches it
        assert_eq!(
            next_event(&mut replacement).await,
            Some(Ok(a_snapshot_of(vec![]))),
            "a watcher that attached while the last watcher left must still be served a snapshot"
        );
        this_host.now_holds(vec![a_session("s-1", "active"), a_session("s-2", "active")]);
        feed.nudge();
        assert_eq!(
            (
                next_event(&mut replacement).await,
                next_event(&mut replacement).await
            ),
            (
                Some(Ok(Event::Upsert(a_session("s-1", "active")))),
                Some(Ok(Event::Upsert(a_session("s-2", "active")))),
            ),
            "a watcher that attached while the last watcher left must not be left on a dead feed"
        );
        // The departing watcher's stream ends only now: its guard's release must not
        // reach a feed the replacement already re-armed.
        drop(leaving);
    }

    #[tokio::test(start_paused = true)]
    async fn a_watcher_recovering_from_a_lagged_backlog_does_not_replay_stale_events_after_its_snapshot(
    ) {
        // Given a watcher whose snapshot has not been read yet
        let feed = a_feed(Arc::<HeldSessions>::default());
        let mut events = feed.watch(false, false);

        // When more events than the feed's 256-event channel holds are broadcast
        // while the snapshot waits, so the watcher's subscription lags
        for i in 0..300 {
            let _ = feed.tx.send((
                SessionListEvent {
                    event: Some(Event::Upsert(a_session("scratch", &format!("state-{i}")))),
                },
                false,
            ));
        }

        // Then the watcher recovers by snapshot, and nothing stale follows it: the drain
        // that guards the snapshot emptied the backlog the channel retained
        assert_eq!(
            next_event(&mut events).await,
            Some(Ok(a_snapshot_of(vec![])))
        );
        assert_eq!(
            next_event(&mut events).await,
            None,
            "events older than the recovery snapshot must not replay after it"
        );
    }
}
