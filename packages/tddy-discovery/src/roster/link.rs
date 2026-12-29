//! The port to the session's **facilitating** daemon, installed once by the program.
//!
//! One place, because the roster stream and the conversation RPCs must reach the same daemon over
//! the same transport: a stream that followed one daemon's roster while conversations opened on
//! another would resolve agent ids against a roster nobody was serving.

use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use tddy_session_tool_client_api::api::{
    FacilitatingDaemon, SessionToolEnvelope, SessionToolTransport,
};

/// The implementation this process was given by its binary, set once at startup.
static FACILITATING_DAEMON: OnceLock<Arc<dyn FacilitatingDaemon>> = OnceLock::new();

/// A facilitating-daemon link was already installed in this process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FacilitatingDaemonAlreadyInstalled;

impl std::fmt::Display for FacilitatingDaemonAlreadyInstalled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "a facilitating-daemon link is already installed in this process"
        )
    }
}

impl std::error::Error for FacilitatingDaemonAlreadyInstalled {}

/// Hand the roster and the conversation RPCs the way to this process's facilitating daemon. The
/// binary calls this once at startup; the first installation wins.
pub fn install_facilitating_daemon(
    daemon: Arc<dyn FacilitatingDaemon>,
) -> Result<(), FacilitatingDaemonAlreadyInstalled> {
    FACILITATING_DAEMON
        .set(daemon)
        .map_err(|_| FacilitatingDaemonAlreadyInstalled)
}

/// The installed link, or the one that has no transport and refuses every connection.
pub(crate) fn installed_facilitating_daemon() -> Arc<dyn FacilitatingDaemon> {
    FACILITATING_DAEMON
        .get()
        .cloned()
        .unwrap_or_else(|| Arc::new(NoFacilitatingDaemon))
}

struct NoFacilitatingDaemon;

#[async_trait]
impl FacilitatingDaemon for NoFacilitatingDaemon {
    fn detect_transport(&self) -> Option<SessionToolTransport> {
        log::warn!(
            target: "tddy_discovery::roster",
            "no facilitating-daemon link is installed (install_facilitating_daemon), so no \
             session-tool transport can be detected"
        );
        None
    }

    async fn connect(
        &self,
        _transport: &SessionToolTransport,
    ) -> Result<(Arc<dyn tddy_rpc::RpcClientTransport>, SessionToolEnvelope), String> {
        Err(
            "no facilitating-daemon link is installed: the program must call \
             install_facilitating_daemon"
                .to_string(),
        )
    }
}
