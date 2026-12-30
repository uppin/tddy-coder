//! The two ports a caller asks a supervisor through: reach one, then ask it.

use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::Path;

use async_trait::async_trait;

use crate::api::error::SupervisorError;
use crate::api::request::{
    SessionStatus, SpawnPtyRequest, SpawnRelayedRequest, SpawnSessionRequest, SpawnedProcess,
};
use crate::api::streamed::{SpawnStreamedRequest, StreamedEvents};

/// Reaches supervisors. No retry and no fallback: a supervisor that is not there is an error.
#[async_trait]
pub trait Supervisors: Send + Sync {
    /// Connect to the supervisor listening on `socket_path`.
    async fn connect(
        &self,
        socket_path: &Path,
    ) -> Result<Box<dyn SupervisorCalls>, SupervisorError>;
}

/// One connection to a supervisor.
#[async_trait]
pub trait SupervisorCalls: std::fmt::Debug + Send + Sync {
    /// Spawn an allowlisted tool as an allowlisted OS user.
    async fn spawn_session(
        &self,
        request: SpawnSessionRequest,
    ) -> Result<SpawnedProcess, SupervisorError>;

    /// Spawn a binary as an OS user, its stdio relayed over the unix socket
    /// `request.relay_socket`, which the caller must already be listening on.
    async fn spawn_relayed(
        &self,
        request: SpawnRelayedRequest,
    ) -> Result<SpawnedProcess, SupervisorError>;

    /// Spawn a binary as an OS user attached to a supervisor-allocated PTY, handing the master
    /// descriptor back over `request.pty_socket`; take it with [`Self::receive_pty_master`].
    async fn spawn_pty(&self, request: SpawnPtyRequest) -> Result<SpawnedProcess, SupervisorError>;

    /// Spawn a binary as an OS user and stream its stderr. A refused request fails this call,
    /// before any event.
    async fn spawn_streamed(
        &self,
        request: SpawnStreamedRequest,
    ) -> Result<StreamedEvents, SupervisorError>;

    /// Liveness and exit code of a session this supervisor spawned.
    async fn session_status(&self, pid: u32) -> Result<SessionStatus, SupervisorError>;

    /// Stop a session and its process group.
    async fn stop_session(&self, pid: u32) -> Result<SessionStatus, SupervisorError>;

    /// Deliver `signal` to a session this supervisor spawned.
    async fn signal_session(&self, pid: u32, signal: i32)
        -> Result<SessionStatus, SupervisorError>;

    /// Take the PTY master the supervisor sent over `handover`, the accepted connection to the
    /// `pty_socket` of a [`Self::spawn_pty`].
    fn receive_pty_master(&self, handover: &UnixStream) -> std::io::Result<OwnedFd>;
}
