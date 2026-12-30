//! The poller: refreshes the watched sessions' rosters on their cadences.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tddy_host_service_api::api::host_roster_port::RosterCaller;

use crate::roster::HostRoster;

/// Drives `HostRoster::refresh_due` for every watched session.
pub struct RosterPoller {
    roster: Arc<HostRoster>,
    watched: Mutex<HashMap<String, RosterCaller>>,
}

impl RosterPoller {
    pub fn new(roster: Arc<HostRoster>) -> Self {
        Self {
            roster,
            watched: Mutex::new(HashMap::new()),
        }
    }

    /// Keep refreshing `session_id`'s roster until `unwatch`.
    pub fn watch(&self, caller: RosterCaller, session_id: &str) {
        self.watched
            .lock()
            .expect("roster poller lock")
            .insert(session_id.to_string(), caller);
    }

    pub fn unwatch(&self, session_id: &str) {
        self.watched
            .lock()
            .expect("roster poller lock")
            .remove(session_id);
    }

    /// One pass over the watched sessions; answers how many hosts were probed.
    pub async fn tick(&self) -> usize {
        let watched: Vec<(String, RosterCaller)> = self
            .watched
            .lock()
            .expect("roster poller lock")
            .iter()
            .map(|(session_id, caller)| (session_id.clone(), caller.clone()))
            .collect();
        let mut total = 0;
        for (session_id, caller) in watched {
            match self.roster.refresh_due(&caller, &session_id).await {
                Ok(views) => total += views.len(),
                Err(err) => log::warn!("roster poll of session {session_id} failed: {err}"),
            }
        }
        total
    }

    /// Tick every `every` until the returned task is aborted.
    pub fn spawn(self: Arc<Self>, every: Duration) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            loop {
                self.tick().await;
                tokio::time::sleep(every).await;
            }
        })
    }
}
