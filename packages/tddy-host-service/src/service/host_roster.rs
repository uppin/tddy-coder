//! The roster RPCs and `GetHostDisk`. The roster ones are routed to the daemon holding the session
//! (`daemon_instance_id`), then served through the `HostRosterPort` with the caller's subject and OS
//! user; `GetHostDisk` is routed to the daemon it names and answered from its data dir's filesystem.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-roster.md

use tddy_rpc::{Request, Response, Status};
use tddy_service::proto::host::{
    AddRosterHostRequest, AddRosterHostResponse, GetHostDiskRequest, GetHostDiskResponse,
    HostRosterEvent, ListHostRosterRequest, ListHostRosterResponse, RemoveRosterHostRequest,
    RemoveRosterHostResponse, WatchHostRosterRequest,
};
use tokio_stream::wrappers::ReceiverStream;

use super::HostServiceImpl;

impl HostServiceImpl {
    pub(crate) async fn list_host_roster_impl(
        &self,
        request: Request<ListHostRosterRequest>,
    ) -> Result<Response<ListHostRosterResponse>, Status> {
        let _ = (request, &self.host_roster);
        // TODO(host-roster): implement
        Err(Status::unimplemented("ListHostRoster"))
    }

    pub(crate) async fn watch_host_roster_impl(
        &self,
        request: Request<WatchHostRosterRequest>,
    ) -> Result<Response<ReceiverStream<Result<HostRosterEvent, Status>>>, Status> {
        let _ = request;
        // TODO(host-roster): implement
        Err(Status::unimplemented("WatchHostRoster"))
    }

    pub(crate) async fn add_roster_host_impl(
        &self,
        request: Request<AddRosterHostRequest>,
    ) -> Result<Response<AddRosterHostResponse>, Status> {
        let _ = request;
        // TODO(host-roster): implement
        Err(Status::unimplemented("AddRosterHost"))
    }

    pub(crate) async fn remove_roster_host_impl(
        &self,
        request: Request<RemoveRosterHostRequest>,
    ) -> Result<Response<RemoveRosterHostResponse>, Status> {
        let _ = request;
        // TODO(host-roster): implement
        Err(Status::unimplemented("RemoveRosterHost"))
    }

    pub(crate) async fn get_host_disk_impl(
        &self,
        request: Request<GetHostDiskRequest>,
    ) -> Result<Response<GetHostDiskResponse>, Status> {
        let _ = request;
        // TODO(host-roster): implement
        Err(Status::unimplemented("GetHostDisk"))
    }
}
