//! The runner's implementation of the [`HostRelay`] port.

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use bytes::Bytes;
use tddy_fs_contract::Fs;
use tddy_stdio_contract::StdioClient;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::api::{
    HostRelay, HostRelayConfig, HostRpcHandler, HostToolHandler, SandboxClient,
    SessionChannelClient,
};
use crate::host_relay::{run_host_relay_with_rpc, StdioSandboxClient};
use crate::runner::{connect_sandbox_client, connect_sandbox_client_uds};

/// Dials and relays with this crate's own functions.
pub struct RunnerHostRelay;

#[async_trait]
impl HostRelay for RunnerHostRelay {
    async fn connect_uds(&self, uds_path: &Path) -> Result<SandboxClient, String> {
        connect_sandbox_client_uds(uds_path)
            .await
            .map_err(|e| format!("{e:#}"))
    }

    async fn connect_tcp(&self, fs: &dyn Fs, ready_marker: &Path) -> Result<SandboxClient, String> {
        connect_sandbox_client(fs, ready_marker)
            .await
            .map_err(|e| format!("{e:#}"))
    }

    fn stdio_client(&self, client: Arc<dyn StdioClient>) -> Box<dyn SessionChannelClient> {
        Box::new(StdioSandboxClient::new(client))
    }

    async fn run_host_relay_with_rpc(
        &self,
        client: Box<dyn SessionChannelClient>,
        tool_handler: Arc<dyn HostToolHandler>,
        rpc_handler: Arc<dyn HostRpcHandler>,
        config: HostRelayConfig,
        stdin_rx: mpsc::UnboundedReceiver<Bytes>,
    ) -> Result<JoinHandle<()>, String> {
        run_host_relay_with_rpc(client, tool_handler, rpc_handler, config, stdin_rx).await
    }
}
