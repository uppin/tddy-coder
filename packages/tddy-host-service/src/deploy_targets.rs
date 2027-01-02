//! What this host can be deployed to (`#remote-deploy` 2/9): per kind its `deploy:` block enables,
//! the listed targets, or why the kind cannot be listed here.
//!
//! Kept out of `host_tooling.rs`, which is over its line budget
//! (`docs/code-issues/oversized-file-host-tooling.md`).

use std::sync::Arc;

use tddy_daemon_kernel_config::{DeployConfig, DeployTargetKind};

use crate::adb_devices::AdbDeviceLister;
use crate::ios_simulators::SimulatorLister;

/// One device an app can be deployed to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeployTarget {
    pub kind: DeployTargetKind,
    /// The simulator's UDID, or the adb serial.
    pub target_id: String,
    /// For an operator: name and runtime, or model.
    pub label: String,
    /// `booted`, or adb's state.
    pub state: String,
}

/// One enabled kind's targets, or why it cannot be listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeployKindListing {
    pub kind: DeployTargetKind,
    pub targets: Vec<DeployTarget>,
    /// `None` when listed; otherwise why not.
    pub unavailable_reason: Option<String>,
}

/// Lists this host's deployment targets.
pub struct DeployTargets {
    config: DeployConfig,
    simulators: Arc<dyn SimulatorLister>,
    adb: Arc<dyn AdbDeviceLister>,
}

impl DeployTargets {
    pub fn new(
        config: DeployConfig,
        simulators: Arc<dyn SimulatorLister>,
        adb: Arc<dyn AdbDeviceLister>,
    ) -> Self {
        Self {
            config,
            simulators,
            adb,
        }
    }

    /// One listing per kind the config enables, iOS first.
    pub fn list(&self) -> Vec<DeployKindListing> {
        // TODO(deploy-targets): implement
        let _ = (&self.config, &self.simulators, &self.adb);
        todo!("deploy-targets: list")
    }
}
