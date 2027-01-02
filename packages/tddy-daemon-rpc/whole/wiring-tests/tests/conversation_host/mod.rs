//! Daemons whose conversations get git worktrees of their own, installed as the composition root
//! installs them.

#![allow(dead_code)] // each suite uses the daemon it needs

use std::path::PathBuf;
use std::sync::Arc;

use tddy_agent_backend::backend::conversation_drivers::LocalConversationDrivers;
use tddy_coding_subagent::DrivenCodingAgentSessions;
use tddy_coding_subagent_api::api::CodingAgentLauncher;
use tddy_daemon_rpc::test_util::TestDaemon;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_session_lifecycle::test_util::test_host;
use tddy_subagent_worktree::GitConversationWorktrees;

/// [`tddy_daemon_rpc::test_util::test_service`] over a host with git conversation worktrees.
pub fn test_service(
    fs: Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: PathBuf,
    assembly: tddy_session_lifecycle_contract::HostAssembly,
) -> TestDaemon {
    a_daemon_over(test_host(fs, sessions_base, assembly))
}

/// [`test_service`] with `launcher` starting every coding-agent subagent.
pub fn test_service_with_coding_agent_launcher(
    fs: Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: PathBuf,
    launcher: Arc<dyn CodingAgentLauncher>,
    assembly: tddy_session_lifecycle_contract::HostAssembly,
) -> TestDaemon {
    let sessions = Arc::new(DrivenCodingAgentSessions::new(Arc::new(
        LocalConversationDrivers::new(tddy_fs_testing::disk_fs()),
    )));
    let headless_files = Arc::new(
        tddy_coding_subagent_headless_files::FsHeadlessConversationFiles::new(
            tddy_fs_testing::disk_fs(),
        ),
    );
    a_daemon_over(
        test_host(fs, sessions_base, assembly).with_coding_agent_launcher(
            launcher,
            sessions,
            headless_files,
        ),
    )
}

fn a_daemon_over(host: DaemonSessionHost) -> TestDaemon {
    let daemon = TestDaemon::from_host(
        host.with_session_tools(tddy_tool_engine::session_tools())
            .with_conversation_worktrees(Arc::new(GitConversationWorktrees)),
    );
    daemon.as_arc().install_sandbox_rpc_bridge();
    daemon
}
