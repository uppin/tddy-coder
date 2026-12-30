//! The port over the host side of a jail: dialing its runner and driving the relay.

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use bytes::Bytes;
use tddy_fs_contract::Fs;
use tddy_stdio_contract::StdioClient;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::api::{
    HostRelayConfig, HostRpcHandler, HostToolHandler, SandboxClient, SessionChannelClient,
};

/// Reaches a jail's runner from the host. The program's wiring installs or passes the
/// implementation; a library that drives jails names only this.
#[async_trait]
pub trait HostRelay: Send + Sync {
    /// Connect to the runner's gRPC server over an AF_UNIX socket.
    async fn connect_uds(&self, uds_path: &Path) -> Result<SandboxClient, String>;

    /// Connect to the runner's gRPC server on the loopback port its ready marker names.
    async fn connect_tcp(&self, fs: &dyn Fs, ready_marker: &Path) -> Result<SandboxClient, String>;

    /// The `SessionChannel` opener over a jail's piped stdio.
    fn stdio_client(&self, client: Arc<dyn StdioClient>) -> Box<dyn SessionChannelClient>;

    /// Open the `SessionChannel` and drive the host side of it; the returned task reads the
    /// jail's frames. `stdin_rx` bytes are written to the jail's PTY.
    async fn run_host_relay_with_rpc(
        &self,
        client: Box<dyn SessionChannelClient>,
        tool_handler: Arc<dyn HostToolHandler>,
        rpc_handler: Arc<dyn HostRpcHandler>,
        config: HostRelayConfig,
        stdin_rx: mpsc::UnboundedReceiver<Bytes>,
    ) -> Result<JoinHandle<()>, String>;
}
