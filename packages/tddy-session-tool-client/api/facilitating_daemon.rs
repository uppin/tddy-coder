//! How a process reaches the daemon facilitating its session.

use std::sync::Arc;

use async_trait::async_trait;

use crate::api::{SessionToolEnvelope, SessionToolTransport};

/// The port to the session's facilitating daemon: which transport this process was spawned with,
/// and a connection over it. The program installs the implementation.
#[async_trait]
pub trait FacilitatingDaemon: Send + Sync {
    /// The transport the spawn environment configured, if any.
    fn detect_transport(&self) -> Option<SessionToolTransport>;

    /// A connection to the daemon over `transport`, with the envelope its requests carry.
    async fn connect(
        &self,
        transport: &SessionToolTransport,
    ) -> Result<(Arc<dyn tddy_rpc::RpcClientTransport>, SessionToolEnvelope), String>;
}
