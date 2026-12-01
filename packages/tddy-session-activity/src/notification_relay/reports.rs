//! Reporting a relay destination's failure to the watches that follow its sessions
//! (`docs/dev/1-WIP/2026-11-30-watch-any-activity.md`): the failure, the once-per-episode pacing
//! and the unreachable settle. Split from `notification_relay` by its file gate.
//!
//! The methods are [`NotificationRelay`]'s — this is an `impl` of the parent's type. The parent's
//! private fields are visible here: a submodule sees its ancestors' private items.

use std::collections::HashMap;
use std::sync::PoisonError;

use super::NotificationRelay;

/// What a relay destination's failure was, as the record it raises names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostRelayFailure {
    /// The host is not on the roster: it cannot take a batch, and has not for a settle period.
    Unreachable,
    /// The host answered the relay call with an unknown internal tool name: a daemon built
    /// before the relay existed. Reported once per episode, with what it answered.
    CannotRelay { answered: String },
}

impl HostRelayFailure {
    /// The record's text: what happened at that host.
    fn text(&self) -> String {
        match self {
            Self::Unreachable => {
                "is on no roster of live hosts: its sessions' events are not relayed while it is gone".to_string()
            }
            Self::CannotRelay { answered } => {
                format!("cannot relay: it answered a relay call with {answered:?}")
            }
        }
    }
}

/// Which destination hosts are off the roster, since when, and which a report already went out for.
#[derive(Default)]
pub(super) struct UnreachableHosts {
    pub(super) since: HashMap<String, std::time::Instant>,
    pub(super) reported: std::collections::HashSet<String>,
    /// The hosts a `cannot relay` report went out for, until one of their calls succeeds.
    pub(super) cannot_relay_reported: std::collections::HashSet<String>,
}

impl NotificationRelay {
    /// Note `host` reachable: its unreachable watch and its once-per-episode report fall away.
    ///
    /// The cannot-relay report is **not** cleared here: this runs before every send, and a host
    /// that answers `unknown tool` is reached by every one of them. It clears when a send of its
    /// succeeds — the only evidence the host can relay again.
    pub(super) fn note_host_reachable(&self, host: &str) {
        let mut unreachable = self
            .unreachable
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        unreachable.since.remove(host);
        unreachable.reported.remove(host);
    }

    /// Note `host`'s failure and report it to the watches that follow its sessions — an
    /// unreachable host past its settle period ([`super::HOST_UNREACHABLE_SETTLE`]), a host that
    /// cannot relay, once per episode — as a
    /// record no reader lists and no watch delivers, which every watch of `project_id` reports as
    /// lost (`relay_lost`-style: counted, never an event). Never silent, and never twice in a row.
    pub(super) fn note_host_failure(
        &self,
        project_id: &str,
        host: &str,
        os_user: &str,
        failure: HostRelayFailure,
    ) {
        {
            let mut unreachable = self
                .unreachable
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            match &failure {
                HostRelayFailure::Unreachable => {
                    let since = unreachable
                        .since
                        .entry(host.to_string())
                        .or_insert(std::time::Instant::now());
                    if since.elapsed() < self.unreachable_settle {
                        return;
                    }
                    if !unreachable.reported.insert(host.to_string()) {
                        return;
                    }
                }
                HostRelayFailure::CannotRelay { .. } => {
                    if !unreachable.cannot_relay_reported.insert(host.to_string()) {
                        return;
                    }
                }
            }
        }
        let text = format!("host {host} {}", failure.text());
        if let Err(e) = self
            .log
            .append_host_report(project_id, os_user, host, &text)
        {
            log::warn!(
                target: "tddy_session_activity::notification_relay",
                "could not record that {text}: {e:#}"
            );
        }
    }
}
