//! A session host's test fixtures.

mod local_shell;

pub use local_shell::AShellOfThisMachine;
use tddy_session_lifecycle_contract::HostAssembly;

/// A host's assembly for a test: the sandbox fixture, the stub git, the test framing and the test
/// PTY spawner.
pub fn a_host_assembly() -> HostAssembly {
    HostAssembly {
        sandbox: tddy_sandbox_testing::a_sandbox_ports(),
        git: tddy_workspace_bins::git_stub::git_resolver(),
        framing: tddy_stdio_testing::framing(),
        ptys: tddy_pty_testing::a_pty_spawner(),
    }
}
