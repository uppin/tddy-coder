//! A test daemon whose host is given git: the testing crate's, since this crate's own suites may
//! not name `tddy-git`. The handlers take the host's git when they are installed, so it is given
//! before `TestDaemon::from_host`.

use std::path::PathBuf;
use std::sync::Arc;

use tddy_daemon_rpc::test_util::TestDaemon;

/// [`tddy_daemon_rpc::test_util::test_service`] over a host given git and the tool engine.
pub fn test_service(
    fs: Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: PathBuf,
    assembly: tddy_session_lifecycle_contract::HostAssembly,
) -> TestDaemon {
    let daemon = TestDaemon::from_host(
        tddy_session_lifecycle::test_util::test_host(fs, sessions_base, assembly)
            .with_host_git(tddy_git_testing::repo_git())
            .with_session_tools(tddy_tool_engine::session_tools()),
    );
    daemon.as_arc().install_sandbox_rpc_bridge();
    daemon
}
