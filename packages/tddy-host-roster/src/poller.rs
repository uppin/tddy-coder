//! The poller: refreshes the watched sessions' rosters on their cadences.

use std::sync::Arc;
use std::time::Duration;

use tddy_host_service::host_roster_port::RosterCaller;

use crate::roster::HostRoster;

/// Drives `HostRoster::refresh_due` for every watched session.
pub struct RosterPoller {
    roster: Arc<HostRoster>,
}

impl RosterPoller {
    pub fn new(roster: Arc<HostRoster>) -> Self {
        Self { roster }
    }

    /// Keep refreshing `session_id`'s roster until `unwatch`.
    pub fn watch(&self, caller: RosterCaller, session_id: &str) {
        let _ = (caller, session_id, &self.roster);
        todo!("TODO(host-roster): implement")
    }

    pub fn unwatch(&self, session_id: &str) {
        let _ = session_id;
        todo!("TODO(host-roster): implement")
    }

    /// One pass over the watched sessions; answers how many hosts were probed.
    pub async fn tick(&self) -> usize {
        todo!("TODO(host-roster): implement")
    }

    /// Tick every `every` until the returned task is aborted.
    pub fn spawn(self: Arc<Self>, every: Duration) -> tokio::task::JoinHandle<()> {
        let _ = every;
        todo!("TODO(host-roster): implement")
    }
}
