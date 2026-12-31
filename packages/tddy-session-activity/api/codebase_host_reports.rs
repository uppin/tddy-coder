//! The four reports `tddy-daemon-livekit` makes on a split session's codebase host: the
//! discovery snapshots that name which hosts are visible, and the outcome of calls to a host.
//!
//! The watcher that turns these reports into `connected` / `disconnected` activity keeps its
//! state in `tddy-session-activity`; this port is only the reporting surface, so the crate
//! that discovers peers and forwards their calls names no watcher type.

use tddy_session_activity_rules::codebase_connection::CodebaseHostSubscription;

/// What a codebase host's presence is reported to, as calls and snapshots settle it.
pub trait CodebaseHostReports: Send + Sync {
    /// One discovery snapshot: `visible` are the daemon instance ids in the common room now,
    /// taken at `now_unix_ms`. A watched host missing from it is away since now unless
    /// already away.
    fn peers_visible(&self, visible: &[String], now_unix_ms: u64);

    /// A call to `host` went unanswered (`failure` is the failure as the caller saw it): the
    /// host is away since `now_unix_ms` unless already away.
    fn call_unanswered(&self, host: &str, failure: &str, now_unix_ms: u64);

    /// A call to `host` was answered at `now_unix_ms`: the host answers again.
    fn call_answered(&self, host: &str, now_unix_ms: u64);

    /// Settle what is due at `now_unix_ms`: announce every host away for at least the
    /// debounce, once. Called on a timer so a host that left and never sends another
    /// snapshot is still announced.
    fn settle_due(&self, now_unix_ms: u64);
}

/// Who watches the codebase hosts of split sessions.
pub trait CodebaseHostWatch: Send + Sync {
    /// Watch the codebase host of `subscription`'s session.
    fn subscribe(&self, subscription: CodebaseHostSubscription);
}
