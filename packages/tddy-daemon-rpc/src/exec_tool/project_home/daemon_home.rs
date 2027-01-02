use crate::exec_tool::home_terminal_leases::{HomeTerminalClaimKey, HomeTerminalLeases};
use crate::exec_tool::project_home::listing::session_rows;
use crate::exec_tool::project_home::listing::SessionRow;
use crate::exec_tool::project_home_remote::PeerSessionLists;
use crate::families::ProviderAccountsPort;
use crate::{CatalogRpcHandler, ProjectRpcHandler};
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use tddy_changeset_api::api::session_names::SessionNames;
use tddy_changeset_format::session_lifecycle::{
    unified_session_dir_path, validate_session_id_segment,
};
use tddy_daemon_kernel_api::api::UserDirs;
use tddy_host_service_api::api::caller_hosts::CallerHosts;
use tddy_service_interface::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_session_activity_api::api::project_notifications::ProjectNotifications;
use tddy_session_activity_api::api::session_answers::SessionAnswers;
use tddy_session_activity_api::api::session_records::SessionRecords;
use tddy_session_lifecycle::connection_service::launch_ports::LaunchSessions;
use tddy_session_lifecycle::connection_service::session_acting_identity::SessionAccountAccess;
use tddy_session_lifecycle::connection_service::PeerRoutedActivity;
use tddy_session_lifecycle::terminal_session_adapter::DaemonTerminalSessionStore;
use tddy_session_worktree_api::api::session_worktree_git::SessionWorktreeGit;
use tddy_terminal_rpc_api::api::TerminalControl;
use tddy_tool_engine::automation_tools::{execute_automation_tool, is_automation_tool};
use tddy_tool_engine::metrics_tools::{execute_metrics_tool, is_metrics_tool};
use tddy_tool_engine::project_home_answer_tools::{
    execute_project_home_answer_tool, is_project_home_answer_tool,
};
use tddy_tool_engine::project_home_inbox_tools::{
    execute_project_home_inbox_tool, is_project_home_inbox_tool,
};
use tddy_tool_engine::project_home_lifecycle_tools::{
    execute_project_home_lifecycle_tool, is_project_home_lifecycle_tool,
};
use tddy_tool_engine::project_home_notify_tools::{
    execute_project_home_notify_tool, is_project_home_notify_tool,
};
use tddy_tool_engine::project_home_terminal_tools::{
    execute_project_home_terminal_tool, is_project_home_terminal_tool,
};
use tddy_tool_engine::project_home_tools::execute_project_home_tool;
use tddy_tool_engine::project_home_turn_tools::{
    execute_project_home_turn_tool, is_project_home_turn_tool,
};
use tddy_tool_engine::project_home_watch_stream_tools::{
    execute_project_home_watch_stream_tool, is_project_home_watch_stream_tool,
};
use tddy_tool_engine::project_home_watch_tools::{
    execute_project_home_watch_tool, is_project_home_watch_tool,
};
use tddy_tool_engine_api::api::start_ledger::SessionStartLedger;
use tddy_worktree_service_api::api::host_worktrees::{HostWorktrees, ProjectWorktreeSizes};
use tddy_worktree_service_rules::removal::no_worktree_operations;
use tddy_worktree_service_rules::session_target::HomeCaller;

/// [`ProjectHomePort`] over this host, for one caller: the host's session list and start run as the
/// caller's token, and the session store is read for the worktrees the resolver needs.
///
/// Cloned to hand one to the group-session spawn's start port
/// ([`HomeGroupSessionStarts`](crate::exec_tool::work_item_git_tools::group_legs::HomeGroupSessionStarts))
/// beside the port the call itself runs through.
#[derive(Clone)]
pub(in crate::exec_tool) struct DaemonProjectHome {
    /// The filesystem port every session-directory, changeset and agent-record read of this
    /// handler runs through, shared with the daemon that serves it.
    pub(in crate::exec_tool) fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    pub(in crate::exec_tool) launch: LaunchSessions,
    pub(super) session_token: String,
    /// The OS user the caller's sessions belong to; the notification log is read for it
    /// (`#home-inbox` 7/8).
    pub(in crate::exec_tool) os_user: String,
    pub(in crate::exec_tool) sessions_base: PathBuf,
    pub(super) tddy_data_dir: PathBuf,
    /// Where a user's sessions and projects live, as the host resolves it.
    pub(super) user_dirs: Arc<dyn UserDirs>,
    /// Reads the signed-in person's vault for a target's GitHub identity, as a session start does.
    pub(super) identity: SessionAccountAccess,
    /// This host, as the eligible-daemon roster names it; every session it lists carries it.
    pub(in crate::exec_tool) daemon_instance_id: String,
    /// This host, by the id that survives this process — what a start records as the
    /// orchestrator's host, so the started session's back channel to it survives this daemon's
    /// restart, which mints the routing id again.
    pub(in crate::exec_tool) durable_instance_id: String,
    /// The `gh` a Local gh project's push token is asked of (`#orchestrators` 10/11).
    pub(in crate::exec_tool) github_cli:
        Arc<dyn tddy_host_service_api::api::github_cli::HostGithubCli>,
    /// The other hosts' listings, for a caller held here; `None` for one held elsewhere, whose own
    /// host fans out.
    pub(in crate::exec_tool) peers: Option<PeerSessionLists>,
    /// The GitHub login the caller's OS user maps to here: what a follow registered on another host
    /// names the watch's owner by (n5).
    pub(in crate::exec_tool) github_user: Option<String>,
    /// What a follow registered on another host is asked with (n5).
    pub(in crate::exec_tool) relay_credentials: super::super::notification_relay::RelayCredentials,
    /// The daemon's worktree size calculator, the one the Worktrees screen reads.
    pub(super) worktree_sizes: Option<Arc<dyn ProjectWorktreeSizes>>,
    /// The host's catalogue, project and host RPCs, which `DescribeSessionStartOptions` answers its
    /// lists from in-process (`#start-parity` 5/9).
    pub(super) catalog: Arc<CatalogRpcHandler>,
    pub(super) projects: Arc<ProjectRpcHandler>,
    pub(super) host_service: Arc<dyn CallerHosts>,
    /// The provider accounts this host's vaults hold; `None` on a host with no credential vaults.
    pub(super) provider_accounts: Option<Arc<dyn ProviderAccountsPort>>,
    /// The terminals `ReadSessionTerminal` reads a session's main terminal through, and
    /// `SendSessionKeys` writes to.
    pub(super) terminals: DaemonTerminalSessionStore,
    /// The calling home session's id, as the caller's own session record names it. Half of the key
    /// its terminal claims are remembered under (`#home-inbox` 5/8).
    pub(super) home_session_id: String,
    /// The daemon instance that owns the calling home session: this host for a caller held here, the
    /// peer that confirmed it otherwise. The other half of that key.
    pub(super) caller_daemon_instance_id: String,
    /// The control lease of every terminal this host serves, the one the browsers claim and steal.
    pub(super) terminal_control: Arc<dyn TerminalControl>,
    /// The control tokens this host's project-home sessions hold on its terminals.
    pub(super) leases: Arc<HomeTerminalLeases>,
    /// The permission prompts this host's hooks hold open, which `AnswerSessionPermission` answers.
    pub(super) answers: Arc<dyn SessionAnswers>,
    /// This host's session records, which list the sessions a tool may address.
    pub(super) records: Arc<dyn SessionRecords>,
    /// Names a session, as `RenameSession` does.
    pub(super) names: Arc<dyn SessionNames>,
    /// The git work on session worktrees a restore runs.
    pub(super) session_worktrees: Arc<dyn SessionWorktreeGit>,
    /// This host's project notification log, which the two inbox tools read (`#home-inbox` 7/8);
    /// `None` on a host with none installed.
    pub(in crate::exec_tool) notification_log: Option<Arc<dyn ProjectNotifications>>,
    /// This host's session watches, which the four watch tools keep (`#activity-wake` 2/3);
    /// `None` on a host with none installed.
    pub(in crate::exec_tool) session_watches:
        Option<Arc<dyn tddy_session_activity_api::api::session_inbox::SessionFollowing>>,
    /// This host's activity surface, which `NotifyOperator` reports through (`#home-inbox` 11/11).
    pub(super) activity: Arc<PeerRoutedActivity>,
    /// This host's automations store, which the four automation tools keep (`#automations` 2/4);
    /// `None` on a host with none installed.
    pub(in crate::exec_tool) automations:
        Option<Arc<dyn tddy_automations_api::api::host_automations::HostAutomations>>,
    /// This host's recorded metrics (`#bounds` 12/13); `None` on a host that records none.
    pub(in crate::exec_tool) metrics_store:
        Option<Arc<dyn tddy_metrics_store_api::api::MetricHistory>>,
}

impl DaemonProjectHome {
    /// The host's worktree sizes, or the refusal of `what` on a host given none.
    pub(super) fn worktree_sizes(
        &self,
        what: &str,
    ) -> anyhow::Result<Arc<dyn ProjectWorktreeSizes>> {
        self.worktree_sizes
            .clone()
            .ok_or_else(|| anyhow::anyhow!(no_worktree_operations(what).message().to_string()))
    }

    /// The host's worktree operations, or the refusal of `what` on a host given none.
    pub(in crate::exec_tool) fn host_worktrees(
        &self,
        what: &str,
    ) -> Result<Arc<dyn HostWorktrees>, String> {
        self.launch
            .worktrees
            .clone()
            .ok_or_else(|| no_worktree_operations(what).message().to_string())
    }

    /// Run `req`'s project-home tool for `home`.
    pub(in crate::exec_tool) async fn execute(
        &self,
        home: &HomeCaller,
        req: &ExecuteToolRequest,
    ) -> ExecuteToolResponse {
        let outcome = if is_project_home_notify_tool(&req.tool_name) {
            execute_project_home_notify_tool(self, home, &req.tool_name, &req.args_json).await
        } else if is_project_home_answer_tool(&req.tool_name) {
            execute_project_home_answer_tool(self, home, &req.tool_name, &req.args_json).await
        } else if is_project_home_inbox_tool(&req.tool_name) {
            execute_project_home_inbox_tool(self, home, &req.tool_name, &req.args_json).await
        } else if is_project_home_watch_stream_tool(&req.tool_name) {
            execute_project_home_watch_stream_tool(self, home, &req.tool_name, &req.args_json).await
        } else if is_project_home_watch_tool(&req.tool_name) {
            execute_project_home_watch_tool(self, home, &req.tool_name, &req.args_json).await
        } else if is_automation_tool(&req.tool_name) {
            execute_automation_tool(self, home, &req.tool_name, &req.args_json).await
        } else if is_metrics_tool(&req.tool_name) {
            execute_metrics_tool(
                self,
                home,
                &req.tool_name,
                &req.args_json,
                std::time::SystemTime::now(),
            )
            .await
        } else if is_project_home_turn_tool(&req.tool_name) {
            execute_project_home_turn_tool(self, home, &req.tool_name, &req.args_json).await
        } else if is_project_home_lifecycle_tool(&req.tool_name) {
            execute_project_home_lifecycle_tool(self, home, &req.tool_name, &req.args_json).await
        } else if is_project_home_terminal_tool(&req.tool_name) {
            execute_project_home_terminal_tool(self, home, &req.tool_name, &req.args_json).await
        } else {
            match crate::resolved_git(&self.launch.git) {
                Ok(git) => {
                    execute_project_home_tool(
                        &git,
                        &self.fs,
                        self,
                        home,
                        &req.tool_name,
                        &req.args_json,
                    )
                    .await
                }
                Err(e) => tddy_tool_engine::ToolOutcome {
                    result_json: serde_json::json!({ "error": e.message() }).to_string(),
                    is_error: true,
                    error_message: e.message().to_string(),
                    job_id: String::new(),
                    job_running: false,
                },
            }
        };
        ExecuteToolResponse {
            result_json: outcome.result_json,
            is_error: outcome.is_error,
            error_message: outcome.error_message,
            job_id: outcome.job_id,
            job_running: outcome.job_running,
        }
    }

    /// The key this caller's claim on `target_session_id`'s terminal is remembered under.
    pub(super) fn claim_key(&self, target_session_id: &str) -> HomeTerminalClaimKey {
        HomeTerminalClaimKey {
            caller_daemon_instance_id: self.caller_daemon_instance_id.clone(),
            caller_session_id: self.home_session_id.clone(),
            target_session_id: target_session_id.to_string(),
        }
    }

    /// The start ledger of `home_session_id`. The first time this daemon process loads it, the
    /// starts it still records as running are recovered: a start is only ever begun in a ledger after
    /// that, so a record still running is one an earlier daemon was draining when it stopped
    /// (`#start-parity` 4/9).
    pub(super) fn start_ledger_of(
        &self,
        home_session_id: &str,
    ) -> anyhow::Result<Arc<dyn SessionStartLedger>> {
        validate_session_id_segment(home_session_id)
            .map_err(|e| anyhow::anyhow!("{}", e.message()))?;
        self.launch.start_ledger_in(&unified_session_dir_path(
            &self.sessions_base,
            home_session_id,
        ))
    }

    pub(super) async fn rows(&self) -> anyhow::Result<Vec<SessionRow>> {
        let sessions_base = self.sessions_base.clone();
        let projects_dir = self
            .user_dirs
            .projects_path_for_user(&self.os_user, Some(&self.tddy_data_dir));
        let live = self.terminals.live_sessions().await;
        let fs = std::sync::Arc::clone(&self.fs);
        let records = Arc::clone(&self.records);
        tokio::task::spawn_blocking(move || {
            session_rows(
                records.as_ref(),
                &fs,
                &sessions_base,
                projects_dir.as_deref(),
                &live,
            )
        })
        .await
        .map_err(|e| anyhow::anyhow!("reading the sessions failed: {e}"))?
    }
}

/// The project `project_id` registered in `projects_dir`, or why it could not be read. `None` is a
/// user with no projects directory, which is refused.
pub(super) fn registered_project(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    projects_dir: Option<&Path>,
    project_id: &str,
) -> Result<tddy_projects::project_storage::ProjectData, String> {
    let projects_dir = projects_dir.ok_or_else(|| "could not resolve projects path".to_string())?;
    tddy_projects::project_storage::find_project_on(fs.as_ref(), projects_dir, project_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "project not found".to_string())
}
