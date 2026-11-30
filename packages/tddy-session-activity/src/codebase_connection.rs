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
//! *visible* instance ids to [`CodebaseConnectionWatcher::on_peers`], and the outcome of calls to
//! the host (a host in the room whose RPC participant does not answer is just as gone) to
//! [`CodebaseConnectionWatcher::on_unanswered`] / [`CodebaseConnectionWatcher::on_answered`]. It
//! publishes one [`SessionNotificationSource::CodebaseConnection`] per **settled transition** per
//! subscribed session: `connected` on first establishment and on return, `disconnected` (with
//! the reason) only once the host has been away for the whole debounce — a flap publishes nothing.
//!
//! The record is the split session's own activity *and* visible to its watchers: the session's
//! agent hears it through its inbox self-watch (so it stops touching the repo while
//! disconnected), and an orchestrator watching the session sees it as `codebase_connection`.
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

/// Whether a codebase host answers this daemon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodebaseHostPresence {
    Connected,
    Disconnected,
}

/// Why a codebase host counts as disconnected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisconnectReason {
    /// The host is no longer in the common room.
    LeftTheRoom,
    /// The host is in the room but did not answer an RPC (e.g. `DEADLINE_EXCEEDED` "peer in common
    /// room but RPC participant did not answer"); the text is the failure as the caller saw it.
    DidNotAnswer(String),
}

/// One transition of one codebase host, as the watcher settled it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodebaseHostTransition {
    /// The host answers — for the first time (`away_ms: None`) or again after being away.
    Connected {
        codebase_host: String,
        away_ms: Option<u64>,
    },
    /// The host stopped answering, and stayed away for the whole debounce.
    Disconnected {
        codebase_host: String,
        reason: DisconnectReason,
    },
}

/// How long a host must stay away before `disconnected` is announced. A host that comes back
/// inside it announces nothing at all — no flap reaches anyone.
pub const DEFAULT_DISCONNECT_DEBOUNCE_MS: u64 = 15_000;

/// The one line a transition reads as:
/// - `codebase host mac-studio connected`
/// - `codebase host mac-studio connected again after 2m 05s`
/// - `codebase host mac-studio disconnected: left the common room`
/// - `codebase host udoo disconnected: did not answer: <failure>`
pub fn codebase_connection_text(transition: &CodebaseHostTransition) -> String {
    let _ = transition;
    todo!("n27 green: codebase_connection_text")
}

/// The activity a transition publishes on the split session itself. Its kind is
/// `AttentionRequired`: the session's own agent must act on both (stop touching the repo; resume).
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

/// A cross-host watch could not follow `session_id` on `host` (the host is unreachable): the
/// `disconnected` record the watch's store keeps for that session instead of failing the whole
/// create / renew / wait. `os_user` and `label` are the watch owner's view of the session.
pub fn unreachable_host_activity(
    session_id: &str,
    os_user: &str,
    label: &str,
    host: &str,
    failure: &str,
    at_unix_ms: u64,
) -> SessionNotification {
    let _ = (session_id, os_user, label, host, failure, at_unix_ms);
    todo!("n27 green: unreachable_host_activity")
}

/// The daemon-wide watcher of every split session's codebase host.
pub struct CodebaseConnectionWatcher {
    _bus: Arc<SessionNotificationBus>,
    _liveness: Arc<dyn SubscriberLiveness>,
    _debounce_ms: u64,
}

impl CodebaseConnectionWatcher {
    pub fn new(
        bus: Arc<SessionNotificationBus>,
        liveness: Arc<dyn SubscriberLiveness>,
        debounce_ms: u64,
    ) -> Self {
        Self {
            _bus: bus,
            _liveness: liveness,
            _debounce_ms: debounce_ms,
        }
    }

    /// Watch `subscription`'s codebase host. Subscribing announces nothing; the first snapshot or
    /// answer that shows the host present announces `connected` (first establishment).
    /// Re-subscribing the same session replaces its subscription (a resume onto another host).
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
    /// A watched host missing from it is *away since now* (reason `LeftTheRoom`) unless already
    /// away. Settles and publishes what is due (see [`Self::settle`]) and answers it.
    pub fn on_peers(&self, visible: &[String], now_unix_ms: u64) -> Vec<CodebaseHostTransition> {
        let _ = (visible, now_unix_ms);
        todo!("n27 green: on_peers")
    }

    /// A call to `host` failed although it may still be in the room (`DidNotAnswer`): the host is
    /// away since now unless already away. Settles and publishes what is due.
    pub fn on_unanswered(
        &self,
        host: &str,
        failure: &str,
        now_unix_ms: u64,
    ) -> Vec<CodebaseHostTransition> {
        let _ = (host, failure, now_unix_ms);
        todo!("n27 green: on_unanswered")
    }

    /// A call to `host` succeeded: it answers again. Settles and publishes what is due.
    pub fn on_answered(&self, host: &str, now_unix_ms: u64) -> Vec<CodebaseHostTransition> {
        let _ = (host, now_unix_ms);
        todo!("n27 green: on_answered")
    }

    /// Announce every host away for at least the debounce (`disconnected`, once) — the daemon calls
    /// it on a timer so a host that left and never sends another snapshot is still announced. One
    /// transition per host, published once per live session on it; sessions the liveness port
    /// reports gone are dropped.
    pub fn settle(&self, now_unix_ms: u64) -> Vec<CodebaseHostTransition> {
        let _ = now_unix_ms;
        todo!("n27 green: settle")
    }

    /// The hosts some live subscription names, sorted.
    pub fn watched_hosts(&self) -> Vec<String> {
        todo!("n27 green: watched_hosts")
    }
}
