//! What this process reaches its host and its session directory through.
//!
//! The program that wires this library installs them once, at startup. Nothing stands in for a
//! missing installation: every use reports it as its own error.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use tddy_session_store_api::api::session_actions::SessionDirActions;
use tddy_toolcall_api::api::client::ToolcallClient;

/// What this process reaches its host and its session directory through.
pub struct HostPorts {
    pub toolcall: Arc<dyn ToolcallClient>,
    pub session_actions: Arc<dyn SessionDirActions>,
}

/// [`install_host_ports`] was called a second time.
#[derive(Debug)]
pub struct HostPortsAlreadyInstalled;

static INSTALLED: OnceLock<HostPorts> = OnceLock::new();

/// Install the process's host ports. The first installation wins.
pub fn install_host_ports(ports: HostPorts) -> Result<(), HostPortsAlreadyInstalled> {
    INSTALLED.set(ports).map_err(|_| HostPortsAlreadyInstalled)
}

/// Relay `request` to the toolcall listener at `socket_path` through the installed client.
pub(crate) async fn dispatch_toolcall(
    socket_path: &Path,
    request: serde_json::Value,
) -> Result<serde_json::Value, String> {
    host_ports()?.toolcall.dispatch(socket_path, request).await
}

/// The installed ports, or the error naming the installation the program missed.
pub(crate) fn host_ports() -> Result<&'static HostPorts, String> {
    INSTALLED.get().ok_or_else(|| {
        "no host ports are installed: the program must call install_host_ports".to_string()
    })
}
