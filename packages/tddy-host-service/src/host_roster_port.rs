//! The hosts-roster port `HostService` serves the roster RPCs through. Defined here and implemented
//! by `tddy-host-roster` (which depends on this crate for the lifecycle types), so the service holds
//! the roster without a crate cycle. Proto-shaped: the roster crate maps its own model.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-roster.md

use async_trait::async_trait;
use tddy_rpc::Status;
use tddy_service_interface::proto::host::{
    HostLaunchScript, HostRosterEvent, RosterHost, RosterHostKindProto,
};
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
    /// Cache a launch script for a host of the caller's roster (#host-launch 1/5).
    async fn put_launch_script(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
        name: &str,
        body: &str,
    ) -> Result<HostLaunchScript, Status>;
    /// The launch scripts cached for a host of the caller's roster.
    async fn get_launch_scripts(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<Vec<HostLaunchScript>, Status>;
    /// The example launch script for a host of the caller's roster, with its kind.
    async fn launch_script_example(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<(String, RosterHostKindProto), Status>;
    /// Install the launch scripts cached for a host of the caller's roster on that
    /// host (#host-launch 2/5): the installed scripts and the probe's output.
    async fn install_launch_scripts(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<(Vec<HostLaunchScript>, String), Status>;
    /// Run only the installed start script's `--probe` on a host of the caller's
    /// roster (#host-launch 2/5).
    async fn probe_launch_scripts(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<String, Status>;
    /// Cache a worktree launch script for a host of the caller's roster and the
    /// repository `repo` (#host-launch 5/5): the stored script and the key the set
    /// was stored under.
    async fn put_worktree_launch_script(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
        repo: &str,
        name: &str,
        body: &str,
    ) -> Result<(HostLaunchScript, String), Status>;
    /// The worktree launch scripts cached for a host of the caller's roster and the
    /// repository `repo`; an empty set when none were put.
    async fn get_worktree_launch_scripts(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
        repo: &str,
    ) -> Result<(Vec<HostLaunchScript>, String), Status>;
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

    async fn put_launch_script(
        &self,
        _caller: &RosterCaller,
        _session_id: &str,
        _host_id: &str,
        _name: &str,
        _body: &str,
    ) -> Result<HostLaunchScript, Status> {
        Err(Status::failed_precondition(NO_HOST_ROSTER))
    }

    async fn get_launch_scripts(
        &self,
        _caller: &RosterCaller,
        _session_id: &str,
        _host_id: &str,
    ) -> Result<Vec<HostLaunchScript>, Status> {
        Err(Status::failed_precondition(NO_HOST_ROSTER))
    }

    async fn launch_script_example(
        &self,
        _caller: &RosterCaller,
        _session_id: &str,
        _host_id: &str,
    ) -> Result<(String, RosterHostKindProto), Status> {
        Err(Status::failed_precondition(NO_HOST_ROSTER))
    }

    async fn install_launch_scripts(
        &self,
        _caller: &RosterCaller,
        _session_id: &str,
        _host_id: &str,
    ) -> Result<(Vec<HostLaunchScript>, String), Status> {
        Err(Status::failed_precondition(NO_HOST_ROSTER))
    }

    async fn probe_launch_scripts(
        &self,
        _caller: &RosterCaller,
        _session_id: &str,
        _host_id: &str,
    ) -> Result<String, Status> {
        Err(Status::failed_precondition(NO_HOST_ROSTER))
    }

    async fn put_worktree_launch_script(
        &self,
        _caller: &RosterCaller,
        _session_id: &str,
        _host_id: &str,
        _repo: &str,
        _name: &str,
        _body: &str,
    ) -> Result<(HostLaunchScript, String), Status> {
        Err(Status::failed_precondition(NO_HOST_ROSTER))
    }

    async fn get_worktree_launch_scripts(
        &self,
        _caller: &RosterCaller,
        _session_id: &str,
        _host_id: &str,
        _repo: &str,
    ) -> Result<(Vec<HostLaunchScript>, String), Status> {
        Err(Status::failed_precondition(NO_HOST_ROSTER))
    }
}
