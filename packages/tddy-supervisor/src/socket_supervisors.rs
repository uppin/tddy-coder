//! The interface's two ports (`tddy-supervisor/api`) over the socket client: what a caller that
//! does not depend on this crate is handed by the program that installs it.

use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::Path;

use async_trait::async_trait;
use tddy_supervisor_api::api::calls::{SupervisorCalls, Supervisors};
use tddy_supervisor_api::api::streamed::{SpawnStreamedRequest, StreamedEvents};

use crate::client::SupervisorClient;
use crate::error::SupervisorError;
use crate::request::{
    SessionStatus, SpawnPtyRequest, SpawnRelayedRequest, SpawnSessionRequest, SpawnedProcess,
};

/// Supervisors reached over their unix socket, with [`SupervisorClient::connect`].
pub struct SocketSupervisors;

#[async_trait]
impl Supervisors for SocketSupervisors {
    async fn connect(
        &self,
        socket_path: &Path,
    ) -> Result<Box<dyn SupervisorCalls>, SupervisorError> {
        Ok(Box::new(SupervisorClient::connect(socket_path).await?))
    }
}

#[async_trait]
impl SupervisorCalls for SupervisorClient {
    async fn spawn_session(
        &self,
        request: SpawnSessionRequest,
    ) -> Result<SpawnedProcess, SupervisorError> {
        SupervisorClient::spawn_session(self, request).await
    }

    async fn spawn_relayed(
        &self,
        request: SpawnRelayedRequest,
    ) -> Result<SpawnedProcess, SupervisorError> {
        SupervisorClient::spawn_relayed(self, request).await
    }

    async fn spawn_pty(&self, request: SpawnPtyRequest) -> Result<SpawnedProcess, SupervisorError> {
        SupervisorClient::spawn_pty(self, request).await
    }

    async fn spawn_streamed(
        &self,
        request: SpawnStreamedRequest,
    ) -> Result<StreamedEvents, SupervisorError> {
        SupervisorClient::spawn_streamed(self, request).await
    }

    async fn session_status(&self, pid: u32) -> Result<SessionStatus, SupervisorError> {
        SupervisorClient::session_status(self, pid).await
    }

    async fn stop_session(&self, pid: u32) -> Result<SessionStatus, SupervisorError> {
        SupervisorClient::stop_session(self, pid).await
    }

    async fn signal_session(
        &self,
        pid: u32,
        signal: i32,
    ) -> Result<SessionStatus, SupervisorError> {
        SupervisorClient::signal_session(self, pid, signal).await
    }

    fn receive_pty_master(&self, handover: &UnixStream) -> std::io::Result<OwnedFd> {
        crate::pty_broker::recv_fd_over_socket(handover)
    }
}
