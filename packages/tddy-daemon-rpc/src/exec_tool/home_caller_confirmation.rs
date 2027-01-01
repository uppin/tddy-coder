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

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use tddy_rpc::{RequestMetadata, Status};
use tddy_service_interface::proto::session::ListSessionsResponse;
use tddy_service_interface::RESERVED_DAEMON_IDENTITY_PREFIX;
use tokio::task::JoinSet;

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
    (forward_timeout / 2).max(Duration::from_secs(1))
}

/// The daemon that forwarded a request, read from the sender's RPC identity (`daemon-<id>`); `None`
/// for a sender that is not a daemon's RPC participant. A hint, never an authority.
pub(crate) fn forwarding_daemon(metadata: &RequestMetadata) -> Option<String> {
    metadata
        .sender_identity
        .as_deref()?
        .strip_prefix(RESERVED_DAEMON_IDENTITY_PREFIX)
        .filter(|daemon| !daemon.is_empty())
        .map(str::to_string)
}

/// Confirm `session_id` at its owner among `peers`, asking `forwarded_by` first, within `within`.
/// PERMISSION_DENIED when no daemon reports the session as its own — naming, when any did not
/// answer in time, which. The message carries no tool name: the caller, who knows the tool, frames
/// it.
pub(crate) async fn confirm_home_caller(
    asker: Arc<dyn SessionsAsker>,
    session_id: &str,
    forwarded_by: Option<&str>,
    peers: &[String],
    within: Duration,
) -> Result<ConfirmedCaller, Status> {
    let mut answered = HashSet::new();
    let search = search_for_owner(asker, session_id, forwarded_by, peers, &mut answered);
    if let Ok(Some(confirmed)) = tokio::time::timeout(within, search).await {
        return Ok(confirmed);
    }
    let mut silent: Vec<&str> = peers
        .iter()
        .map(String::as_str)
        .filter(|peer| !answered.contains(*peer))
        .collect();
    silent.sort_unstable();
    let blame = if silent.is_empty() {
        String::new()
    } else {
        format!(
            "; no answer within {} s from: {}",
            within.as_secs(),
            silent.join(", ")
        )
    };
    Err(Status::permission_denied(format!(
        "no daemon confirms session {session_id} as a project-home session{blame}"
    )))
}

/// The owner's confirmation of `session_id`, `None` once every peer has answered without one.
/// Every peer that answered (even with an error) is added to `answered`, so a caller that gives up
/// on this future knows who stayed silent.
async fn search_for_owner(
    asker: Arc<dyn SessionsAsker>,
    session_id: &str,
    forwarded_by: Option<&str>,
    peers: &[String],
    answered: &mut HashSet<String>,
) -> Option<ConfirmedCaller> {
    let first = forwarded_by.filter(|daemon| peers.iter().any(|peer| peer == daemon));
    if let Some(daemon) = first {
        let (peer, answer) = ask(asker.clone(), daemon.to_string()).await;
        answered.insert(peer.clone());
        if let Some(confirmed) = confirmation_in(answer, session_id, &peer) {
            return Some(confirmed);
        }
    }
    let mut asking = JoinSet::new();
    for peer in peers.iter().filter(|peer| Some(peer.as_str()) != first) {
        asking.spawn(ask(asker.clone(), peer.clone()));
    }
    while let Some(joined) = asking.join_next().await {
        let Ok((peer, answer)) = joined else { continue };
        answered.insert(peer.clone());
        if let Some(confirmed) = confirmation_in(answer, session_id, &peer) {
            return Some(confirmed);
        }
    }
    None
}

type SessionsAnswer = Result<Option<ListSessionsResponse>, Status>;

async fn ask(asker: Arc<dyn SessionsAsker>, peer: String) -> (String, SessionsAnswer) {
    let answer = asker.list_sessions(&peer).await;
    (peer, answer)
}

/// The caller, when `answer` is `peer`'s row for `session_id` that names `peer` itself — the only
/// row believed.
fn confirmation_in(
    answer: SessionsAnswer,
    session_id: &str,
    peer: &str,
) -> Option<ConfirmedCaller> {
    let listed = match answer {
        Ok(Some(listed)) => listed,
        Ok(None) => return None,
        Err(status) => {
            log::info!(
                "project-home caller {session_id}: daemon {peer} could not be asked for its \
                 sessions: {}",
                status.message()
            );
            return None;
        }
    };
    let owned = listed
        .sessions
        .into_iter()
        .find(|s| s.session_id == session_id && s.daemon_instance_id == peer)?;
    Some(ConfirmedCaller {
        session_id: owned.session_id,
        project_id: owned.project_id,
        owner: peer.to_string(),
        listed_role: owned.session_role,
    })
}

#[cfg(test)]
mod tests;
