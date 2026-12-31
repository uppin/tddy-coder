//! `HostRoster` as the [`SessionHostsRoster`] the host tools work it through, each method one call.

use async_trait::async_trait;
use tddy_host_roster_api::api::launch_scripts::{
    HostLaunchScript, HostLaunchScriptSet, WorktreeLaunchScriptSet,
};
use tddy_host_roster_api::api::roster_values::{
    RosterEntry, RosterError, RosterHostKind, RosterHostView,
};
use tddy_host_roster_api::api::session_roster::SessionHostsRoster;
use tddy_host_service_api::api::host_roster_port::RosterCaller;

use crate::roster::HostRoster;

#[async_trait]
impl SessionHostsRoster for HostRoster {
    async fn entries(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<Vec<RosterEntry>, RosterError> {
        HostRoster::entries(self, caller, session_id).await
    }

    async fn view(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<Vec<RosterHostView>, RosterError> {
        HostRoster::view(self, caller, session_id).await
    }

    async fn add(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<RosterEntry, RosterError> {
        HostRoster::add(self, caller, session_id, host_id).await
    }

    async fn remove(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<bool, RosterError> {
        HostRoster::remove(self, caller, session_id, host_id).await
    }

    async fn put_launch_script(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
        name: &str,
        body: &str,
    ) -> Result<HostLaunchScript, RosterError> {
        HostRoster::put_launch_script(self, caller, session_id, host_id, name, body).await
    }

    async fn launch_script_set(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<HostLaunchScriptSet, RosterError> {
        HostRoster::launch_script_set(self, caller, session_id, host_id).await
    }

    async fn launch_script_example(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<(&'static str, RosterHostKind), RosterError> {
        HostRoster::launch_script_example(self, caller, session_id, host_id).await
    }

    async fn install_launch_scripts(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<(Vec<HostLaunchScript>, String), RosterError> {
        HostRoster::install_launch_scripts(self, caller, session_id, host_id).await
    }

    async fn probe_launch_scripts(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<String, RosterError> {
        HostRoster::probe_launch_scripts(self, caller, session_id, host_id).await
    }

    async fn put_worktree_launch_script(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
        repo: &str,
        name: &str,
        body: &str,
    ) -> Result<(HostLaunchScript, String), RosterError> {
        HostRoster::put_worktree_launch_script(self, caller, session_id, host_id, repo, name, body)
            .await
    }

    async fn worktree_launch_script_set(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
        repo: &str,
    ) -> Result<WorktreeLaunchScriptSet, RosterError> {
        HostRoster::worktree_launch_script_set(self, caller, session_id, host_id, repo).await
    }
}
