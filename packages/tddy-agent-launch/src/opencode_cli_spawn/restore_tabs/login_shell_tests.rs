//! Unit tests: a restore on a host with no login-shell lookup installed
//! ([`RosterRestore::login_shells`]) drops a shell tab, naming the builder that installs one.

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_actions_testing::a_tool_host;
use tddy_cli_sessions::cli_session_manager::CliSessionManager;
use tddy_core::tab_roster::{LaunchNode, TabEntry};
use tddy_daemon_sandbox::sandbox_session::SandboxSessionState;
use tddy_daemon_sandbox::tab_jails::{TabJailAgent, TabJailLaunch, TabJailSpawn, TabJails};
use tddy_rpc::Status;
use tddy_service_interface::proto::session::RestoredTabOutcome;

use super::{restore_tab_roster, RosterRestore};
use crate::spec_launch::HostCodingAgents;
use crate::tab_target_shell::{TabTarget, TabTargetShell};

const TAB: &str = "019b-shell-tab";

/// A shell tab needs neither a jail nor a target.
struct Unreached;

#[async_trait]
impl TabJailSpawn for Unreached {
    async fn spawn_shell(
        &self,
        _launch: &TabJailLaunch,
    ) -> Result<Arc<SandboxSessionState>, Status> {
        Err(Status::internal("no jail is started for a shell tab"))
    }

    async fn spawn_agent(
        &self,
        _launch: &TabJailLaunch,
        _agent: &TabJailAgent,
    ) -> Result<Arc<SandboxSessionState>, Status> {
        Err(Status::internal("no jail is started for a shell tab"))
    }
}

impl TabTargetShell for Unreached {
    fn target_of(&self, _session_dir: &Path, _subject: &str) -> Result<TabTarget, Status> {
        Err(Status::internal("no target is resolved for a shell tab"))
    }
}

fn the_builtin_agents() -> HostCodingAgents {
    let registry = tddy_coding_agent_specs::load_agent_registry(
        &tddy_fs_testing::DiskFs,
        Path::new("/nonexistent/tools"),
    )
    .expect("the built-in coding agents load");
    HostCodingAgents::new(
        registry,
        Arc::new(a_tool_host(tddy_fs_testing::disk_fs()).build()),
    )
}

#[tokio::test]
async fn a_shell_tab_restored_without_a_login_shell_lookup_is_dropped_naming_the_builder() {
    // Given
    let session_dir = tempfile::tempdir().expect("a session directory");
    let fs = tddy_fs_testing::disk_fs();
    let cli_manager = Arc::new(
        CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_pty_spawner(tddy_pty_testing::a_pty_spawner()),
    );
    cli_manager
        .tab_rosters()
        .record(
            session_dir.path(),
            TabEntry::new(TAB, vec![LaunchNode::shell()]),
        )
        .await
        .expect("the tab is recorded");

    // When
    let report = restore_tab_roster(
        &fs,
        RosterRestore {
            session_id: "019b-session",
            session_dir: session_dir.path(),
            worktree: session_dir.path(),
            os_user: "dev",
            subject: "dev",
            cli_manager: &cli_manager,
            coding_agents: &the_builtin_agents(),
            roster_store: cli_manager.tab_rosters(),
            tab_jails: &TabJails::new(),
            tab_jail_spawn: &Unreached,
            tab_target_shell: Arc::new(Unreached),
            login_shells: None,
        },
    )
    .await;

    // Then
    assert_eq!(report.len(), 1);
    assert_eq!(report[0].outcome, RestoredTabOutcome::Dropped as i32);
    assert!(
        report[0]
            .reason
            .contains("DaemonSessionHost::with_login_shells"),
        "the reason names the builder, got: {}",
        report[0].reason
    );
}
