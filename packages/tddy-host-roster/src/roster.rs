//! `HostRoster`: a session's entries (automatic ∪ manual − removed), their live views, the changes
//! to them, and the per-host refresh cadences the poller drives.

use std::path::PathBuf;
use std::sync::Arc;

use tddy_host_service::host_lifecycle::HostLifecycleResolver;
use tddy_host_service::host_roster_port::RosterCaller;
use tddy_task::TaskRegistry;
use tokio::sync::broadcast;

use crate::model::{RosterEntry, RosterError, RosterHostView, RosterUpdate};
use crate::ports::{DiskProbe, HostDirectory, RosterClock, RosterSessionSource};
use crate::store::HostRosterStore;

/// The sessions base (`<data>` holding `sessions/<id>`) of an OS user.
pub type SessionsBaseOf = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;

/// Everything a roster reads through.
pub struct HostRosterDeps {
    pub sessions_base_of: SessionsBaseOf,
    pub store: HostRosterStore,
    pub sessions: Arc<dyn RosterSessionSource>,
    pub directory: Arc<dyn HostDirectory>,
    pub lifecycles: Arc<dyn HostLifecycleResolver>,
    pub tasks: TaskRegistry,
    pub disk: Arc<dyn DiskProbe>,
    pub clock: Arc<dyn RosterClock>,
    /// This daemon's routing id: where a session's own host and its lifecycle tasks live.
    pub local_daemon_instance_id: String,
}

/// The hosts rosters of the sessions this daemon holds.
pub struct HostRoster {
    deps: HostRosterDeps,
    updates: broadcast::Sender<RosterUpdate>,
}

impl HostRoster {
    pub fn new(deps: HostRosterDeps) -> Self {
        let (updates, _) = broadcast::channel(64);
        Self { deps, updates }
    }

    /// The session's entries: automatic (merged per host) and manual, minus removed automatic ones.
    pub async fn entries(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<Vec<RosterEntry>, RosterError> {
        let _ = (caller, session_id, &self.deps);
        todo!("TODO(host-roster): implement")
    }

    /// The session's entries with their latest live state (refreshing hosts never probed yet).
    pub async fn view(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<Vec<RosterHostView>, RosterError> {
        let _ = (caller, session_id);
        todo!("TODO(host-roster): implement")
    }

    /// Add `host_id` by hand (known to the host directory); answers its entry.
    pub async fn add(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<RosterEntry, RosterError> {
        let _ = (caller, session_id, host_id);
        todo!("TODO(host-roster): implement")
    }

    /// Remove any entry; answers whether one was there.
    pub async fn remove(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<bool, RosterError> {
        let _ = (caller, session_id, host_id);
        todo!("TODO(host-roster): implement")
    }

    /// Probe the hosts whose cadence is due (30 s; 5 s while a lifecycle task runs; disk every 5 min)
    /// and publish an update when the view changed; answers the current view.
    pub async fn refresh_due(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<Vec<RosterHostView>, RosterError> {
        let _ = (caller, session_id);
        todo!("TODO(host-roster): implement")
    }

    /// Probe every host now (after an add, a remove or a lifecycle operation).
    pub async fn refresh_now(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<Vec<RosterHostView>, RosterError> {
        let _ = (caller, session_id);
        todo!("TODO(host-roster): implement")
    }

    /// Every roster change from now on.
    pub fn subscribe(&self) -> broadcast::Receiver<RosterUpdate> {
        self.updates.subscribe()
    }
}
