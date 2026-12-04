//! `RosterPort`: the roster as `HostService` serves it (`HostRosterPort`), in proto terms.
//! `UnknownHost` → NOT_FOUND, `NotOwner` → PERMISSION_DENIED, `NoSuchSession` → NOT_FOUND, the rest
//! → INTERNAL.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_host_service::host_roster_port::{HostRosterPort, RosterCaller};
use tddy_rpc::Status;
use tddy_service::proto::host::{HostRosterEvent, RosterHost};
use tokio::sync::mpsc;

use crate::model::RosterHostView;
use crate::poller::RosterPoller;
use crate::roster::HostRoster;

/// The proto form of one live entry.
pub fn roster_host_of(view: &RosterHostView) -> RosterHost {
    let _ = view;
    todo!("TODO(host-roster): implement")
}

/// [`HostRosterPort`] over a [`HostRoster`]; a watch also keeps the session on the poller.
pub struct RosterPort {
    roster: Arc<HostRoster>,
    poller: Arc<RosterPoller>,
}

impl RosterPort {
    pub fn new(roster: Arc<HostRoster>, poller: Arc<RosterPoller>) -> Self {
        Self { roster, poller }
    }
}

#[async_trait]
impl HostRosterPort for RosterPort {
    async fn list(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<Vec<RosterHost>, Status> {
        let _ = (caller, session_id, &self.roster, &self.poller);
        todo!("TODO(host-roster): implement")
    }

    async fn watch(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<mpsc::Receiver<Result<HostRosterEvent, Status>>, Status> {
        let _ = (caller, session_id);
        todo!("TODO(host-roster): implement")
    }

    async fn add(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<RosterHost, Status> {
        let _ = (caller, session_id, host_id);
        todo!("TODO(host-roster): implement")
    }

    async fn remove(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<bool, Status> {
        let _ = (caller, session_id, host_id);
        todo!("TODO(host-roster): implement")
    }
}
