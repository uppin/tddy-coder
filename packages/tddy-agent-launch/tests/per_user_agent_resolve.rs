//! Per-user coding agent binary resolution contract (`#supervised-rpi5 5/5`):
//! `HostCodingAgents::resolve_for_user` resolves the agent binary inside `os_user`'s environment
//! through `RemoteShell` even when absent from the daemon's own `PATH` and `$HOME`.

use std::path::PathBuf;

use async_trait::async_trait;
use tddy_agent_launch::host_coding_agents::no_coding_agents;
use tddy_agent_launch::spec_launch::{HostCodingAgents, SpecLaunchError};
use tddy_coding_agent_specs::load_agent_registry;
use tddy_remote_shell::{
    ExecOutput, ExecRequest, RemoteShell, RemoteShellError, ShellAddress, StreamedExec,
};

/// Host-independent stub: every `*_BINARY` env name resolves to one real executable stub
/// file, so daemon dependency resolution never consults the machine running the test.
struct EveryBinaryAt(std::path::PathBuf);

impl tddy_actions_contract::ToolHost for EveryBinaryAt {
    fn env_var(&self, name: &str) -> Option<String> {
        name.ends_with("_BINARY")
            .then(|| self.0.display().to_string())
    }

    fn path_dirs(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn is_executable_file(&self, path: &std::path::Path) -> bool {
        tddy_actions_testing::a_tool_host(tddy_fs_testing::disk_fs())
            .build()
            .is_executable_file(path)
    }

    fn canonicalize(&self, path: &std::path::Path) -> std::io::Result<PathBuf> {
        tddy_actions_testing::a_tool_host(tddy_fs_testing::disk_fs())
            .build()
            .canonicalize(path)
    }
}

fn stub_daemon_dep_host(stub: std::path::PathBuf) -> std::sync::Arc<EveryBinaryAt> {
    std::sync::Arc::new(EveryBinaryAt(stub))
}

fn write_executable_stub(dir: &std::path::Path) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    // Given a real 0o755 stub file backing every `*_BINARY` env lookup
    let stub = dir.join("stub-binary");
    std::fs::write(&stub, "#!/bin/sh\n").expect("a stub binary");
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755))
        .expect("an executable stub binary");
    stub
}

struct FixedCommandVShell {
    output: ExecOutput,
}

#[async_trait]
impl RemoteShell for FixedCommandVShell {
    fn address(&self) -> ShellAddress {
        ShellAddress::new("stub", "mantas")
    }

    async fn exec(&self, _request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        Ok(self.output.clone())
    }

    async fn exec_streamed(&self, _command: &str) -> Result<StreamedExec, RemoteShellError> {
        Err(RemoteShellError::Spawn("unused".to_string()))
    }

    fn interactive(&self, command: &str) -> tddy_remote_shell::InteractiveCommand {
        tddy_remote_shell::InteractiveCommand {
            argv: vec![
                std::ffi::OsString::from("/bin/sh"),
                std::ffi::OsString::from("-c"),
                std::ffi::OsString::from(command),
            ],
            env: Vec::new(),
            exit: tddy_remote_shell::InteractiveExit::ClientStatus,
        }
    }
}

#[tokio::test]
async fn resolve_for_user_finds_an_agent_binary_under_the_target_users_home_via_remote_shell() {
    // Given built-in coding agent specs (no local claude binary needed on daemon PATH),
    // stub daemon deps so resolution never consults the machine running the test, and a
    // user shell reporting `/home/mantas/.local/bin/claude`
    let empty_tools_dir = tempfile::tempdir().expect("tempdir");
    let bin_dir = tempfile::tempdir().expect("tempdir");
    let registry = load_agent_registry(&tddy_fs_testing::DiskFs, empty_tools_dir.path())
        .expect("load builtin agents");
    let host = no_coding_agents(std::sync::Arc::new(
        tddy_actions_testing::a_tool_host(tddy_fs_testing::disk_fs()).build(),
    ));
    let agents = HostCodingAgents::try_new(
        registry,
        stub_daemon_dep_host(write_executable_stub(bin_dir.path())),
    )
    .expect("build HostCodingAgents");
    let _ = host;
    let user_shell = FixedCommandVShell {
        output: ExecOutput {
            status: 0,
            stdout: b"/home/mantas/.local/bin/claude\n".to_vec(),
            stderr: Vec::new(),
        },
    };

    // When resolving `claude` for `mantas` through `user_shell`
    let resolved = agents
        .resolve_for_user("claude", None, "mantas", &user_shell)
        .await
        .expect("resolve_for_user finds the user's binary via RemoteShell");

    // Then the resolved tool points at `/home/mantas/.local/bin/claude`
    assert_eq!(
        resolved.tool.binary,
        PathBuf::from("/home/mantas/.local/bin/claude")
    );
}

#[tokio::test]
async fn resolve_for_user_returns_unresolvable_when_user_shell_cannot_find_the_binary() {
    // Given stub daemon deps so the failure comes from the RemoteShell (not the host),
    // and a user shell where `command -v` exits 1 (not installed for that user)
    let empty_tools_dir = tempfile::tempdir().expect("tempdir");
    let bin_dir = tempfile::tempdir().expect("tempdir");
    let registry = load_agent_registry(&tddy_fs_testing::DiskFs, empty_tools_dir.path())
        .expect("load builtin agents");
    let agents = HostCodingAgents::try_new(
        registry,
        stub_daemon_dep_host(write_executable_stub(bin_dir.path())),
    )
    .expect("build HostCodingAgents");
    let missing_shell = FixedCommandVShell {
        output: ExecOutput {
            status: 1,
            stdout: Vec::new(),
            stderr: Vec::new(),
        },
    };

    // When resolving `claude` for `mantas`
    let err = agents
        .resolve_for_user("claude", None, "mantas", &missing_shell)
        .await
        .expect_err("missing binary must fail fast");

    // Then the error is `SpecLaunchError::Tool(ToolError::Unresolvable { .. })`
    assert!(
        matches!(
            err,
            SpecLaunchError::Tool(tddy_actions_tools::ToolError::Unresolvable { .. })
        ),
        "expected ToolError::Unresolvable, got: {err:?}"
    );
}
