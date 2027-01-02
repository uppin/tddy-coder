//! Daemons whose coding-agent conversations open as the composition root opens them.

#![allow(dead_code)] // each suite uses the daemon it needs

use std::path::PathBuf;
use std::sync::Arc;

use tddy_agent_backend::backend::conversation_drivers::LocalConversationDrivers;
use tddy_coding_subagent::DrivenCodingAgentSessions;
use tddy_coding_subagent_api::api::{
    CodingAgentLauncher, CodingAgentSessions, HeadlessConversationFiles,
};
use tddy_coding_subagent_headless_files::FsHeadlessConversationFiles;
use tddy_daemon_rpc::test_util::TestDaemon;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;

/// The sessions a daemon opens over the drivers that run on this host.
pub fn host_coding_agent_sessions() -> Arc<dyn CodingAgentSessions> {
    Arc::new(DrivenCodingAgentSessions::new(Arc::new(
        LocalConversationDrivers::new(tddy_fs_testing::disk_fs()),
    )))
}

/// [`tddy_daemon_rpc::test_util::test_service`] with `launcher` starting every coding-agent
/// subagent — a test injects one that records each launch and points it at `tddy-acp-stub`.
pub fn test_service_with_coding_agent_launcher(
    fs: Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: PathBuf,
    launcher: Arc<dyn CodingAgentLauncher>,
    assembly: tddy_session_lifecycle_contract::HostAssembly,
) -> TestDaemon {
    a_daemon_over(
        tddy_session_lifecycle::test_util::test_host(fs, sessions_base, assembly)
            .with_coding_agent_launcher(
                launcher,
                host_coding_agent_sessions(),
                host_headless_files(),
            ),
    )
}

/// The headless conversation files on this host's disk, as the daemon installs them.
pub fn host_headless_files() -> Arc<dyn HeadlessConversationFiles> {
    Arc::new(FsHeadlessConversationFiles::new(tddy_fs_testing::disk_fs()))
}

/// [`test_service_with_coding_agent_launcher`] over a host that authenticates real session tokens
/// ([`tddy_session_lifecycle::test_util::signing_test_host`]), with the credentials it accepts.
pub fn signing_test_service_with_coding_agent_launcher(
    fs: Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: PathBuf,
    launcher: Arc<dyn CodingAgentLauncher>,
    assembly: tddy_session_lifecycle_contract::HostAssembly,
) -> (
    TestDaemon,
    tddy_session_lifecycle::test_util::SignedTestCredentials,
) {
    let (host, credentials) =
        tddy_session_lifecycle::test_util::signing_test_host(fs, sessions_base, assembly);
    let daemon = a_daemon_over(host.with_coding_agent_launcher(
        launcher,
        host_coding_agent_sessions(),
        host_headless_files(),
    ));
    (daemon, credentials)
}

fn a_daemon_over(host: DaemonSessionHost) -> TestDaemon {
    let daemon = TestDaemon::from_host(host.with_session_tools(tddy_tool_engine::session_tools()));
    daemon.as_arc().install_sandbox_rpc_bridge();
    daemon
}
