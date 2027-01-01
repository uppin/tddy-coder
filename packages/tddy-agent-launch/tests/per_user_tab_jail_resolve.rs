//! Per-user agent resolution for jailed tabs (`#supervised-rpi5` follow-up to #1253):
//! a jailed agent tab on a supervised host whose session user differs from the daemon
//! user must run the agent binary resolved under the session user's home, not the
//! daemon host's binary. The planner seam under test is
//! `TabJailAgentPlanner::plan_on_route_for_user`, which [G] adds: it resolves the
//! agent through the session user's shell (`RemoteShell`, as
//! `HostCodingAgents::resolve_for_user` does) before the synchronous grant lowering.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use pretty_assertions::{assert_eq, assert_ne};
use tddy_actions_contract::ToolHost;
use tddy_agent_launch::spec_launch::HostCodingAgents;
use tddy_agent_launch::tab_jail_agent::TabJailAgentPlanner;
use tddy_coding_agent_specs::load_agent_registry;
use tddy_daemon_sandbox::tab_jails::{TabJailAgent, TabJailLaunch, TabJailPaths};
use tddy_remote_shell::{
    ExecOutput, ExecRequest, RemoteShell, RemoteShellError, ShellAddress, StreamedExec,
};

/// Host-independent stub: every `*_BINARY` env name resolves to one real executable
/// stub file, so daemon-side resolution never consults the machine running the test.
struct EveryBinaryAt(PathBuf);

impl ToolHost for EveryBinaryAt {
    fn env_var(&self, name: &str) -> Option<String> {
        name.ends_with("_BINARY")
            .then(|| self.0.display().to_string())
    }

    fn path_dirs(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn is_executable_file(&self, path: &Path) -> bool {
        tddy_actions_testing::a_tool_host(tddy_fs_testing::disk_fs())
            .build()
            .is_executable_file(path)
    }

    fn canonicalize(&self, path: &Path) -> std::io::Result<PathBuf> {
        tddy_actions_testing::a_tool_host(tddy_fs_testing::disk_fs())
            .build()
            .canonicalize(path)
    }
}

fn write_executable_stub(dir: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    let stub = dir.join("stub-binary");
    std::fs::write(&stub, "#!/bin/sh\n").expect("a stub binary");
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755))
        .expect("an executable stub binary");
    stub
}

/// A session user's shell that answers every `command -v` with one fixed path.
struct FixedCommandVShell {
    output: ExecOutput,
}

#[async_trait]
impl RemoteShell for FixedCommandVShell {
    fn address(&self) -> ShellAddress {
        ShellAddress::new("stub", "sessionuser")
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
async fn a_jailed_agent_tab_on_a_supervised_host_resolves_its_agent_under_the_session_users_home() {
    // Given the built-in agents on a daemon host whose `claude` is a stub binary, a
    // jailed tab for `sessionuser` (not the daemon user), and that user's shell
    // reporting `/home/sessionuser/.local/bin/claude`
    let empty_tools_dir = tempfile::tempdir().expect("an empty tools dir");
    let bin_dir = tempfile::tempdir().expect("a bin directory");
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let registry = load_agent_registry(&tddy_fs_testing::DiskFs, empty_tools_dir.path())
        .expect("the built-in agents load");
    let daemon_stub = write_executable_stub(bin_dir.path());
    let agents = HostCodingAgents::try_new(registry, Arc::new(EveryBinaryAt(daemon_stub.clone())))
        .expect("the built-in agents are usable");
    let fs = tddy_fs_testing::disk_fs();
    let planner = TabJailAgentPlanner {
        fs: &fs,
        coding_agents: &agents,
        tddy_home: scratch.path(),
        host_home: scratch.path(),
        sandbox_ports: &tddy_sandbox_testing::a_sandbox_ports(),
    };
    let root = scratch.path().join("tab");
    let launch = TabJailLaunch {
        session_id: "019d3a10-7c2e-7b40-9e51-2a6c0f4d8b11".to_string(),
        terminal_id: "019d3a10-0000-7000-8000-0000000a6e17".to_string(),
        session_dir: scratch.path().join("session"),
        worktree: scratch.path().join("worktree"),
        paths: TabJailPaths {
            root: root.clone(),
            ipc_socket: PathBuf::from("/tmp/tddy-tab-test.sock"),
            ready_marker: root.join("sandbox.ready"),
            exec_plan: root.join("exec-plan.json"),
            profile: root.join("sandbox.sb"),
            egress_dir: root.join("egress"),
            scratch_dir: root.join(".work"),
        },
        os_user: "sessionuser".to_string(),
        login_shell: "/bin/zsh".to_string(),
        subject: "ada".to_string(),
    };
    let agent = TabJailAgent {
        harness: "claude-cli".to_string(),
        conversation_id: "5f3c0000-0000-7000-8000-00000000a6e1".to_string(),
        resume: false,
    };
    let user_shell = FixedCommandVShell {
        output: ExecOutput {
            status: 0,
            stdout: b"/home/sessionuser/.local/bin/claude\n".to_vec(),
            stderr: Vec::new(),
        },
    };

    // When the tab's jail is planned for the session user through their shell
    let plan = planner
        .plan_on_route_for_user(&launch, &agent, None, "sessionuser", &user_shell)
        .await
        .expect("the jailed agent tab is planned for the session user");

    // Then the tab runs the session user's claude, never the daemon host's stub
    assert_eq!(
        plan.exec_plan.argv.first().map(String::as_str),
        Some("/home/sessionuser/.local/bin/claude")
    );
    assert_ne!(
        plan.exec_plan.argv.first().map(String::as_str),
        Some(daemon_stub.to_string_lossy().as_ref())
    );
}
