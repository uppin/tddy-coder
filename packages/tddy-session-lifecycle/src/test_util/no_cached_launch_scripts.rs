//! A launch scripts source for the suites that start and resume sessions on a target.

use std::path::Path;

use tddy_host_roster_api::api::launch_scripts::{
    CachedLaunchScripts, HostLaunchScriptSet, WorktreeLaunchScriptSet,
};
use tddy_host_roster_api::api::roster_values::RosterError;

/// A source that holds no script for any host or repository, so a launch on a target takes the
/// many-call path and carries no worktree scripts — what a tddy home nothing was put into does.
/// A launch on a target on a host with no source at all fails.
pub struct NoCachedLaunchScripts;

impl CachedLaunchScripts for NoCachedLaunchScripts {
    fn host_scripts(&self, _tddy_home: &Path) -> Result<Vec<HostLaunchScriptSet>, RosterError> {
        Ok(Vec::new())
    }

    fn worktree_scripts(
        &self,
        _tddy_home: &Path,
    ) -> Result<Vec<WorktreeLaunchScriptSet>, RosterError> {
        Ok(Vec::new())
    }
}
