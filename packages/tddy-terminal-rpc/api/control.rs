//! The single-screen control lease: its port and the values it returns.

use async_trait::async_trait;
use tokio::sync::broadcast;

/// The single-screen terminal control mutex: at most one screen drives a session's terminals.
///
/// A port rather than state the implementation crate keeps, because the lease is per *host*: the same
/// session is served by exactly one daemon, and that daemon's other surfaces (session deletion, the
/// LiveKit bridge) read and clear the same lease.
#[async_trait]
pub trait TerminalControl: Send + Sync {
    /// Issue the lease, or refuse and name the holder. `steal` evicts the current holder.
    async fn claim(&self, session_id: &str, screen_id: &str, steal: bool) -> ControlClaim;

    /// Whether `control_token` may drive `session_id`'s terminals. A session with no lease is
    /// uncontrolled and accepts any token, including the empty one.
    async fn verify(&self, session_id: &str, control_token: &str) -> bool;

    /// The screen holding the lease, or `None` when the session is uncontrolled.
    async fn holder_screen_id(&self, session_id: &str) -> Option<String>;

    /// Give the lease up: `true` when `control_token` was the session's current lease and the
    /// session is now uncontrolled, `false` when it was not — another screen took it since, or it
    /// was never held — and nothing changed (`#orchestra` 7/9).
    async fn release(&self, session_id: &str, control_token: &str) -> bool;

    /// Lease changes across all sessions; the service's `watch_terminal_control` filters to its own.
    fn subscribe(&self) -> broadcast::Receiver<ControlChange>;
}

/// The outcome of a [`TerminalControl::claim`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlClaim {
    /// The caller now holds the lease and must present `control_token` on subsequent control RPCs.
    Granted { control_token: String },
    /// Another screen holds the lease.
    Denied { holder_screen_id: String },
}

/// Broadcast payload emitted when a session's control lease changes hands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlChange {
    pub session_id: String,
    pub holder_screen_id: String,
}
