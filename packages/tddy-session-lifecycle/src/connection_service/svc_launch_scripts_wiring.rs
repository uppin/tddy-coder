//! The session host's source of cached launch scripts.

use std::sync::Arc;

use super::DaemonSessionHost;

impl DaemonSessionHost {
    /// Install what reads the launch scripts cached in the tddy home (builder), which a CLI
    /// agent's start or resume on a target reads. Without it such a launch fails with
    /// `FAILED_PRECONDITION`.
    #[must_use]
    pub fn with_launch_scripts(
        mut self,
        scripts: Arc<dyn tddy_host_roster_api::api::launch_scripts::CachedLaunchScripts>,
    ) -> Self {
        self.debug_assert_rpc_families_not_installed("with_launch_scripts");
        self.ports.launch_scripts = Some(scripts);
        self
    }
}
