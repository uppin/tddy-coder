//! A split-repo session's connection to its **codebase host** becomes activity (work item n27).
//!
//! A split session runs its agent on one daemon and its codebase on another (the *codebase host*,
//! `codebase_daemon_instance_id`). When that host leaves the common room the agent's file, git and
//! LSP calls start failing with no explanation; an orchestrator watching the session learns
//! nothing until the agent stalls. This module turns the host's presence into two activities of
//! **the split session itself** — `disconnected` and `connected` — so any watch on the session (an
//! orchestrator's, the drawer's) sees them, exactly like its other activity.
//!
//! [`CodebaseConnectionWatcher`] holds no loop, no clock and no LiveKit handle. The daemon's
//! common-room discovery already produces peer snapshots (`CommonRoomPeerRegistry::sync_from_room`
//! → `HostRegistry::record_snapshot(seen, departed, now)`); the wiring hands each snapshot's
//! *visible* instance ids to [`CodebaseConnectionWatcher::on_peers`], which publishes one
//! [`SessionNotificationSource::CodebaseConnection`] per **transition** per subscribed session.
//! A steady state publishes nothing; a host seen for the first time is the baseline.
//!
//! TODO(n27 green): everything below `todo!`s — this is the red-phase contract.

use std::sync::Arc;

use tddy_daemon_kernel::session_notification::{SessionNotification, SessionNotificationSource};

use crate::session_notifications::SessionNotificationBus;
pub use crate::trunk_watch::SubscriberLiveness;

/// One split session whose codebase lives on another daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodebaseHostSubscription {
    pub session_id: String,
    pub os_user: String,
    pub project_id: String,
    /// The session's repo label (the drawer's label for it).
    pub label: String,
    /// The codebase host's daemon instance id.
    pub codebase_host: String,
}

/// Whether a codebase host is reachable from this daemon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodebaseHostPresence {
    Connected,
    Disconnected,
}

/// One transition of one codebase host, as `on_peers` saw it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodebaseHostTransition {
    pub codebase_host: String,
    pub to: CodebaseHostPresence,
    /// For `Connected` after a `Disconnected`: how long the host was away.
    pub away_ms: Option<u64>,
}

/// The one line a transition reads as, e.g. `codebase host mac-studio disconnected` or
/// `codebase host mac-studio connected again after 2m 05s`.
pub fn codebase_connection_text(transition: &CodebaseHostTransition) -> String {
    let _ = transition;
    todo!("n27 green: codebase_connection_text")
}

/// The activity a transition publishes on `subscription`'s own session.
pub fn codebase_connection_activity(
    subscription: &CodebaseHostSubscription,
    transition: &CodebaseHostTransition,
    at_unix_ms: u64,
) -> SessionNotification {
    let _ = (
        subscription,
        transition,
        at_unix_ms,
        SessionNotificationSource::CodebaseConnection,
    );
    todo!("n27 green: codebase_connection_activity")
}

/// The daemon-wide watcher of every split session's codebase host.
pub struct CodebaseConnectionWatcher {
    _bus: Arc<SessionNotificationBus>,
    _liveness: Arc<dyn SubscriberLiveness>,
}

impl CodebaseConnectionWatcher {
    pub fn new(bus: Arc<SessionNotificationBus>, liveness: Arc<dyn SubscriberLiveness>) -> Self {
        Self {
            _bus: bus,
            _liveness: liveness,
        }
    }

    /// Watch `subscription`'s codebase host. The host's presence starts as the last snapshot saw
    /// it (or unknown until the next one): subscribing announces nothing. Re-subscribing the same
    /// session replaces its subscription (a resume onto another host).
    pub fn subscribe(&self, subscription: CodebaseHostSubscription) {
        let _ = subscription;
        todo!("n27 green: subscribe")
    }

    /// Stop watching `session_id` (the session stopped, ended or was deleted).
    pub fn unsubscribe(&self, session_id: &str) {
        let _ = session_id;
        todo!("n27 green: unsubscribe")
    }

    /// One discovery snapshot: `visible` are the daemon instance ids in the common room now.
    /// Publishes one activity per subscribed, live session whose host changed presence, drops
    /// subscribers the liveness port reports gone, and answers the transitions it saw (one per
    /// host, however many sessions share it).
    pub fn on_peers(&self, visible: &[String], now_unix_ms: u64) -> Vec<CodebaseHostTransition> {
        let _ = (visible, now_unix_ms);
        todo!("n27 green: on_peers")
    }

    /// The hosts some live subscription names, sorted.
    pub fn watched_hosts(&self) -> Vec<String> {
        todo!("n27 green: watched_hosts")
    }
}
