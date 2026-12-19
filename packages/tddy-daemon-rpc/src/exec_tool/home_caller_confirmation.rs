//! The caller of a forwarded project-home tool, confirmed at the daemon that owns it
//! (`#deaf-peer` 3/5).
//!
//! A peer that receives such a call does not hold the calling session, so it asks the daemons it
//! knows for their `ListSessions` with the caller's token, and believes only a row a daemon reports
//! **for itself**. 2026-12-19 that question went to every peer one after another, each with the
//! full forward deadline, so a single silent third daemon made the caller's own forward expire and
//! blame the daemon that was answering.
//!
//! Now:
//!
//! - the daemon that **forwarded** the call is asked first — the transport's sender identity, a
//!   hint written by the sender, which decides only who is asked first;
//! - if it does not confirm, every other peer is asked at once and the first confirmation wins;
//! - all of it is bounded by [`confirmation_deadline`] — half this daemon's forward timeout — so
//!   the answer reaches the caller before its own forward gives up, and a refusal names each daemon
//!   that did not answer in time.
//!
//! Feature doc: docs/ft/daemon/project-concept.md § Project-home tools.

use std::sync::Arc;
use std::time::Duration;

use tddy_rpc::{RequestMetadata, Status};
use tddy_service::proto::session::ListSessionsResponse;

/// One daemon's `ListSessions` for the caller, asked through the common room.
#[async_trait::async_trait]
pub(crate) trait SessionsAsker: Send + Sync {
    /// `peer`'s sessions visible to the caller's token; `Ok(None)` when the peer has nothing to
    /// say (no such route). No deadline: [`confirm_home_caller`] bounds the whole question.
    async fn list_sessions(&self, peer: &str) -> Result<Option<ListSessionsResponse>, Status>;
}

/// The calling session as its owner reported it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConfirmedCaller {
    pub session_id: String,
    pub project_id: String,
    /// The daemon that owns the session — the one whose row was believed.
    pub owner: String,
    /// The role the owner's `ListSessions` row lists for it.
    pub listed_role: String,
}

/// How long confirming a caller may take: half `forward_timeout`, so a confirmation that cannot
/// finish still answers before the caller's own forward — sized by the same setting — gives up.
pub(crate) fn confirmation_deadline(forward_timeout: Duration) -> Duration {
    // TODO(forward-blame): implement
    let _ = forward_timeout;
    unimplemented!("TODO(forward-blame): confirmation_deadline")
}

/// The daemon that forwarded a request, read from the sender's RPC identity (`daemon-<id>`); `None`
/// for a sender that is not a daemon's RPC participant. A hint, never an authority.
pub(crate) fn forwarding_daemon(metadata: &RequestMetadata) -> Option<String> {
    // TODO(forward-blame): implement
    let _ = metadata;
    unimplemented!("TODO(forward-blame): forwarding_daemon")
}

/// Confirm `session_id` at its owner among `peers`, asking `forwarded_by` first, within `within`.
/// PERMISSION_DENIED when no daemon reports the session as its own — naming, when any did not
/// answer in time, which.
pub(crate) async fn confirm_home_caller(
    asker: Arc<dyn SessionsAsker>,
    session_id: &str,
    forwarded_by: Option<&str>,
    peers: &[String],
    within: Duration,
) -> Result<ConfirmedCaller, Status> {
    // TODO(forward-blame): implement
    let _ = (asker, session_id, forwarded_by, peers, within);
    unimplemented!("TODO(forward-blame): confirm_home_caller")
}

#[cfg(test)]
mod tests;
