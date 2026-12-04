//! One shared, pushed session list per OS user: what `WatchSessions` streams.
//!
//! The sessions drawer used to poll `ListSessions` every two seconds per open tab, and each poll
//! scanned every session directory on the blocking pool and re-asked every peer daemon (71k calls in
//! 51 h of the 2026-12-04 Desktop log). A feed lists this host once per change — a session
//! notification or a sessions-directory change calls [`SessionListFeed::nudge`] — or on a slow
//! fallback, and lists each peer on its own pacing (15 s, stretching to 60 s while the peer's
//! answer does not change). Every watcher shares those listings: ten tabs cost what one does.

use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use futures_util::stream::Stream;
use tddy_rpc::Status;
use tddy_service::proto::session::{SessionEntry, SessionListEvent};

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

/// One user's shared session list.
pub struct SessionListFeed {
    own: Arc<dyn SessionLister>,
    peers: Arc<dyn PeerSessionLister>,
    pacing: FeedPacing,
}

impl SessionListFeed {
    #[must_use]
    pub fn new(
        own: Arc<dyn SessionLister>,
        peers: Arc<dyn PeerSessionLister>,
        pacing: FeedPacing,
    ) -> Arc<Self> {
        Arc::new(Self { own, peers, pacing })
    }

    /// Re-list this host now: a session notification arrived or the sessions directory changed.
    pub fn nudge(&self) {
        // TODO(watch-sessions): implement — wake the feed's listing task.
    }

    /// Follow the list: first a `snapshot` (with `include_peers`, peers' sessions merged in and the
    /// unreachable ones named), then an `upsert` per session that appears or changes, a `removed` per
    /// session that goes, and `unreachable` whenever the set of silent peers changes.
    pub fn watch(self: &Arc<Self>, include_peers: bool) -> SessionListEvents {
        // TODO(watch-sessions): implement — one listing task per feed, fanned out to every watcher.
        let _ = (include_peers, &self.own, &self.peers, self.pacing);
        Box::pin(futures_util::stream::empty())
    }
}
