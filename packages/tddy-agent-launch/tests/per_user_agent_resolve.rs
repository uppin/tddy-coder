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
    // Given built-in coding agent specs (no local claude binary needed on daemon PATH) and a
    // user shell reporting `/home/mantas/.local/bin/claude`
    let empty_tools_dir = tempfile::tempdir().expect("tempdir");
    let registry = load_agent_registry(empty_tools_dir.path()).expect("load builtin agents");
    let host = no_coding_agents();
    let agents = HostCodingAgents::try_new(
        registry,
        std::sync::Arc::new(tddy_actions::tool::ProcessToolHost),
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
    // Given a user shell where `command -v` exits 1 (not installed for that user)
    let empty_tools_dir = tempfile::tempdir().expect("tempdir");
    let registry = load_agent_registry(empty_tools_dir.path()).expect("load builtin agents");
    let agents = HostCodingAgents::try_new(
        registry,
        std::sync::Arc::new(tddy_actions::tool::ProcessToolHost),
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
            SpecLaunchError::Tool(tddy_actions::tool::ToolError::Unresolvable { .. })
        ),
        "expected ToolError::Unresolvable, got: {err:?}"
    );
}
