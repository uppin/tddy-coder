//! The hosts-roster port `HostService` serves the roster RPCs through. Defined here and implemented
//! by `tddy-host-roster` (which depends on this crate for the lifecycle types), so the service holds
//! the roster without a crate cycle. Proto-shaped: the roster crate maps its own model.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-roster.md

use async_trait::async_trait;
use tddy_rpc::Status;
use tddy_service::proto::host::{HostRosterEvent, RosterHost};
use tokio::sync::mpsc;

/// Who is asking: the signed-in person and the OS user their sessions belong to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RosterCaller {
    pub subject: String,
    pub os_user: String,
}

/// A session's hosts roster, as `HostService` serves it.
#[async_trait]
pub trait HostRosterPort: Send + Sync {
    async fn list(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<Vec<RosterHost>, Status>;
    /// The roster now, then the whole roster on every change, until the receiver is dropped.
    async fn watch(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<mpsc::Receiver<Result<HostRosterEvent, Status>>, Status>;
    async fn add(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<RosterHost, Status>;
    async fn remove(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<bool, Status>;
}

/// The port of a daemon that keeps no rosters: every call is refused, saying so.
pub struct NoHostRoster;

/// The refusal of [`NoHostRoster`].
pub const NO_HOST_ROSTER: &str = "this daemon keeps no hosts rosters";

#[async_trait]
impl HostRosterPort for NoHostRoster {
    async fn list(
        &self,
        _caller: &RosterCaller,
        _session_id: &str,
    ) -> Result<Vec<RosterHost>, Status> {
        Err(Status::failed_precondition(NO_HOST_ROSTER))
    }

    async fn watch(
        &self,
        _caller: &RosterCaller,
        _session_id: &str,
    ) -> Result<mpsc::Receiver<Result<HostRosterEvent, Status>>, Status> {
        Err(Status::failed_precondition(NO_HOST_ROSTER))
    }

    async fn add(
        &self,
        _caller: &RosterCaller,
        _session_id: &str,
        _host_id: &str,
    ) -> Result<RosterHost, Status> {
        Err(Status::failed_precondition(NO_HOST_ROSTER))
    }

    async fn remove(
        &self,
        _caller: &RosterCaller,
        _session_id: &str,
        _host_id: &str,
    ) -> Result<bool, Status> {
        Err(Status::failed_precondition(NO_HOST_ROSTER))
    }
}
