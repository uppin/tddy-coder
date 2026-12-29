//! The host relay this process was given by its binary: what reaches a jail's runner.

use std::sync::{Arc, OnceLock};

use tddy_sandbox_runner_api::api::HostRelay;

static HOST_RELAY: OnceLock<Arc<dyn HostRelay>> = OnceLock::new();

/// A relay was already installed in this process; the first one stays.
#[derive(Debug)]
pub struct HostRelayAlreadyInstalled;

impl std::fmt::Display for HostRelayAlreadyInstalled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a sandbox host relay is already installed")
    }
}

impl std::error::Error for HostRelayAlreadyInstalled {}

/// Nothing installed a relay in this process.
#[derive(Debug)]
pub struct NoHostRelay;

impl std::fmt::Display for NoHostRelay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("no sandbox host relay is installed in this process")
    }
}

impl std::error::Error for NoHostRelay {}

/// Hand this process's host relay to the sandbox bridge.
///
/// The binary calls this once at startup, because it is the one that chooses the implementation.
/// Until it is called, reaching a jail fails with [`NoHostRelay`].
pub fn install_host_relay(relay: Arc<dyn HostRelay>) -> Result<(), HostRelayAlreadyInstalled> {
    HOST_RELAY.set(relay).map_err(|_| HostRelayAlreadyInstalled)
}

/// The installed relay.
pub fn host_relay() -> Result<Arc<dyn HostRelay>, NoHostRelay> {
    HOST_RELAY.get().cloned().ok_or(NoHostRelay)
}
