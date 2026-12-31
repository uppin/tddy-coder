//! A session's hosts roster, as the host tools work it.

use async_trait::async_trait;
use tddy_host_service_api::api::host_roster_port::RosterCaller;

use crate::api::launch_scripts::{HostLaunchScript, HostLaunchScriptSet, WorktreeLaunchScriptSet};
use crate::api::roster_values::{RosterEntry, RosterError, RosterHostKind, RosterHostView};

/// The hosts roster of a caller's sessions. Every call is refused for a session the caller does
/// not own, and every call that names a host for one that is not on its roster.
#[async_trait]
pub trait SessionHostsRoster: Send + Sync {
    /// The session's entries.
    async fn entries(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<Vec<RosterEntry>, RosterError>;

    /// The session's entries with their latest live state.
    async fn view(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<Vec<RosterHostView>, RosterError>;

    /// Add `host_id` by hand; answers its entry.
    async fn add(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<RosterEntry, RosterError>;

    /// Remove any entry; answers whether one was there.
    async fn remove(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<bool, RosterError>;

    /// Cache `body` as the launch script `name` for `host_id`.
    async fn put_launch_script(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
        name: &str,
        body: &str,
    ) -> Result<HostLaunchScript, RosterError>;

    /// The launch scripts cached for `host_id`.
    async fn launch_script_set(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<HostLaunchScriptSet, RosterError>;

    /// The example launch script for `host_id`'s kind.
    async fn launch_script_example(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<(&'static str, RosterHostKind), RosterError>;

    /// Install the scripts cached for `host_id` on it and probe them; answers the scripts as
    /// recorded and the probe's output.
    async fn install_launch_scripts(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<(Vec<HostLaunchScript>, String), RosterError>;

    /// Run only the installed start script's probe on `host_id`.
    async fn probe_launch_scripts(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<String, RosterError>;

    /// Cache `body` as the worktree launch script `name` for `host_id` and `repo`; answers the
    /// script and the repository's key.
    async fn put_worktree_launch_script(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
        repo: &str,
        name: &str,
        body: &str,
    ) -> Result<(HostLaunchScript, String), RosterError>;

    /// The worktree launch scripts cached for `host_id` and `repo`.
    async fn worktree_launch_script_set(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
        repo: &str,
    ) -> Result<WorktreeLaunchScriptSet, RosterError>;
}
