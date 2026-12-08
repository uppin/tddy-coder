//! The host's side of [`tddy_session_activity::codebase_connection`]: the one watcher of every
//! split session's codebase host, installed with the session-notification bus; the split start and
//! resume that subscribe a session to its host; and the tick that settles the watcher so a host
//! that left and never answers again is still announced.

use std::sync::Arc;
use std::time::Duration;

use tddy_session_activity::codebase_connection::{
    CodebaseConnectionWatcher, DEFAULT_DISCONNECT_DEBOUNCE_MS,
};

use super::svc_trunk_watch_wiring::HostLiveness;
use super::DaemonSessionHost;

/// How often the watcher is settled: the granularity of a `disconnected` announcement once a host
/// has been away for the whole debounce. The watcher debounces on its own; this only bounds the
/// delay.
const SETTLE_TICK: Duration = Duration::from_secs(1);

/// The watcher and the session-liveness it prunes by, held together.
pub(crate) struct CodebaseWatching {
    watcher: Arc<CodebaseConnectionWatcher>,
    liveness: Arc<HostLiveness>,
}

impl DaemonSessionHost {
    /// Watch every split session's codebase host, publishing each settled transition on the bus
    /// the watcher was built with. Nothing is announced until a session is subscribed and the
    /// host's presence changes. `liveness` is the host's shared session-liveness — the trunk
    /// watch's when one is driven here, so "which sessions are live" has one answer.
    pub fn with_codebase_watch(
        mut self,
        watcher: Arc<CodebaseConnectionWatcher>,
        liveness: Arc<HostLiveness>,
    ) -> Self {
        self.installs.codebase_watching = Some(Arc::new(CodebaseWatching { watcher, liveness }));
        self
    }

    /// The codebase-connection watcher installed with [`Self::with_codebase_watch`], or `None` on
    /// a host with none.
    pub fn codebase_watcher(&self) -> Option<Arc<CodebaseConnectionWatcher>> {
        self.installs
            .codebase_watching
            .as_ref()
            .map(|w| Arc::clone(&w.watcher))
    }

    /// The task that refreshes the sessions' liveness and settles the watcher every
    /// [`SETTLE_TICK`] — the daemon's own announcements of a host that stopped answering without
    /// another discovery snapshot or call ever saying so. `None` on a host with no watcher.
    pub fn spawn_codebase_settle(&self) -> Option<tokio::task::JoinHandle<()>> {
        let (watcher, liveness) = match &self.installs.codebase_watching {
            Some(watching) => (
                Arc::clone(&watching.watcher),
                Arc::clone(&watching.liveness),
            ),
            None => return None,
        };
        let host = self.clone();
        Some(tokio::spawn(async move {
            let mut tick = tokio::time::interval(SETTLE_TICK);
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            tick.tick().await; // consume the immediate first tick
            loop {
                tick.tick().await;
                liveness.refresh(host.live_sessions().await);
                liveness.forget_expired_starts();
                watcher.settle(tddy_daemon_kernel::now_unix_ms());
            }
        }))
    }
}

/// Build the watcher a host drives, on `bus`, pruning its subscriptions by `liveness` — the host's
/// shared session-liveness, so a stopped session is dropped by the same evidence every watcher
/// reads.
pub fn a_codebase_connection_watcher(
    bus: Arc<crate::session_notifications::SessionNotificationBus>,
    liveness: Arc<HostLiveness>,
) -> Arc<CodebaseConnectionWatcher> {
    Arc::new(CodebaseConnectionWatcher::new(
        bus,
        liveness,
        DEFAULT_DISCONNECT_DEBOUNCE_MS,
    ))
}
