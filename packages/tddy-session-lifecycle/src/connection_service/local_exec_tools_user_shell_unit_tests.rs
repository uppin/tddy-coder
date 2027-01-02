//! Unsandboxed workspace tools on a supervised host run through the session's OS user shell
//! rather than inside the daemon process.
//!
//! Covers both halves of the contract:
//! - [`LocalExecTools::run_exec_tool_locally`] routes `HostWorktree` calls through the
//!   [`UserToolShells`] port whenever it returns a shell, fails closed on resolution refusal, and
//!   never falls back to the local filesystem when the user shell is unreachable.
//! - [`BackendUserToolShells`] returns `None` for `ForkedWorker` or a same-user supervised call,
//!   returns an `OsUserShell` for a cross-user supervised call, and refuses empty or unresolvable
//!   users under a supervisor.

#![cfg(test)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_daemon_sandbox::api::{
    WorkspaceSandbox, WorkspaceSandboxProvisioner, WorkspaceSandboxSpec,
};
use tddy_daemon_sandbox::workspace_tool_sandbox::WorkspaceSandboxRegistry;
use tddy_remote_shell_api::api::{
    ExecOutput, ExecRequest, InteractiveCommand, InteractiveExit, RemoteShell, RemoteShellError,
    ShellAddress, SshShells, StreamedExec,
};
use tddy_sandbox_api::api::SandboxError;
use tddy_service_interface::proto::exec_tools::ExecuteToolRequest;
use tddy_spawn::supervisor_client::SpawnBackendChoice;
use tddy_task_contract::MemTasks;
use tddy_tool_engine_api::api::session_tools::SessionTools;

use super::jail_relaunch::JailRelaunch;
use super::local_exec_tools::{
    BackendUserToolShells, LocalExecTools, LocalExecToolsPorts, UserToolShells,
};
use super::session_tools_double::RecordedTools;
use tddy_session_agents::session_agent_clone::HostedAgentClones;

const SESSION_ID: &str = "01a29f00-0000-7000-8000-000000000001";
const ALICE: &str = "alice";

struct UnusedProvisioner;

#[async_trait::async_trait]
impl WorkspaceSandboxProvisioner for UnusedProvisioner {
    async fn provision(
        &self,
        _spec: &WorkspaceSandboxSpec,
    ) -> Result<Arc<dyn WorkspaceSandbox>, SandboxError> {
        panic!("unsandboxed workspace session must never provision a jail")
    }
}

/// An in-memory `RemoteShell` fake recording every command executed through it.
#[derive(Clone)]
struct RecordingShell {
    user: String,
    commands: Arc<Mutex<Vec<String>>>,
    exact_answers: Arc<Mutex<HashMap<String, ExecOutput>>>,
    substring_answers: Arc<Mutex<Vec<(String, ExecOutput)>>>,
    unreachable: Arc<Mutex<Option<String>>>,
}

impl RecordingShell {
    fn new(user: &str) -> Self {
        Self {
            user: user.to_string(),
            commands: Arc::new(Mutex::new(Vec::new())),
            exact_answers: Arc::new(Mutex::new(HashMap::new())),
            substring_answers: Arc::new(Mutex::new(Vec::new())),
            unreachable: Arc::new(Mutex::new(None)),
        }
    }

    fn answers(&self, command: &str, output: ExecOutput) {
        self.exact_answers
            .lock()
            .unwrap()
            .insert(command.to_string(), output);
    }

    fn answers_containing(&self, needle: &str, output: ExecOutput) {
        self.substring_answers
            .lock()
            .unwrap()
            .push((needle.to_string(), output));
    }

    fn is_unreachable(&self, detail: &str) {
        *self.unreachable.lock().unwrap() = Some(detail.to_string());
    }

    fn commands_run(&self) -> Vec<String> {
        self.commands.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl RemoteShell for RecordingShell {
    fn address(&self) -> ShellAddress {
        ShellAddress::new("os-user", self.user.clone())
    }

    async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        self.commands.lock().unwrap().push(request.command.clone());
        if let Some(detail) = self.unreachable.lock().unwrap().clone() {
            return Err(RemoteShellError::Spawn(detail));
        }
        if let Some(answer) = self.exact_answers.lock().unwrap().get(&request.command) {
            return Ok(answer.clone());
        }
        for (needle, answer) in self.substring_answers.lock().unwrap().iter() {
            if request.command.contains(needle) {
                return Ok(answer.clone());
            }
        }
        Err(RemoteShellError::Spawn(format!(
            "unexpected command in test shell: {}",
            request.command
        )))
    }

    async fn exec_streamed(&self, _command: &str) -> Result<StreamedExec, RemoteShellError> {
        Err(RemoteShellError::Spawn(
            "streamed exec unused in unit test".to_string(),
        ))
    }

    fn interactive(&self, _command: &str) -> InteractiveCommand {
        InteractiveCommand {
            argv: Vec::new(),
            env: Vec::new(),
            exit: InteractiveExit::ClientStatus,
        }
    }
}

struct FixedUserShell {
    result: Result<Option<Arc<dyn RemoteShell>>, String>,
}

impl UserToolShells for FixedUserShell {
    fn shell_for(&self, _os_user: &str) -> Result<Option<Arc<dyn RemoteShell>>, String> {
        self.result.clone()
    }
}

struct Harness {
    tools: LocalExecTools,
    sessions: tempfile::TempDir,
    worktree: tempfile::TempDir,
    recorded: RecordedTools,
}

impl Harness {
    fn new(user_shells: Arc<dyn UserToolShells>) -> Self {
        Self::of_session_on(None, user_shells, None)
    }

    /// A session whose tools run on `ssh_config_host` when it names one, on a host given
    /// `ssh_shells`.
    fn of_session_on(
        ssh_config_host: Option<&str>,
        user_shells: Arc<dyn UserToolShells>,
        ssh_shells: Option<Arc<dyn SshShells>>,
    ) -> Self {
        let recorded = RecordedTools::default();
        let session_tools = Some(recorded.as_session_tools());
        Self {
            recorded,
            ..Self::given(ssh_config_host, user_shells, ssh_shells, session_tools)
        }
    }

    /// [`Self::of_session_on`], on a host given `session_tools`.
    fn given(
        ssh_config_host: Option<&str>,
        user_shells: Arc<dyn UserToolShells>,
        ssh_shells: Option<Arc<dyn SshShells>>,
        session_tools: Option<SessionTools>,
    ) -> Self {
        let sessions = tempfile::tempdir().expect("sessions tempdir");
        let worktree = tempfile::tempdir().expect("worktree tempdir");
        let session_dir = unified_session_dir_path(sessions.path(), SESSION_ID);
        std::fs::create_dir_all(&session_dir).expect("create session dir");
        let mut meta = tddy_session_split::service_util::starting_session_metadata(
            SESSION_ID,
            "proj-1",
            "workspace",
        );
        meta.repo_path = Some(worktree.path().display().to_string());
        meta.sandbox = Some(false);
        meta.ssh_config_host = ssh_config_host.map(str::to_string);
        tddy_core::write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &meta)
            .expect("write session metadata");

        let tools = LocalExecTools::new(LocalExecToolsPorts {
            task_registry: Arc::new(MemTasks::new()),
            workspace_sandboxes: Arc::new(WorkspaceSandboxRegistry::new()),
            workspace_sandbox_provisioner: Arc::new(UnusedProvisioner),
            jail_relaunch: Arc::new(JailRelaunch::default()),
            hosted_agent_clones: Arc::new(HostedAgentClones::new()),
            user_shells,
            ssh_shells,
            session_tools,
            git: tddy_workspace_bins::git_stub::git_resolver(),
            fs: tddy_fs_testing::disk_fs(),
        });
        Self {
            tools,
            sessions,
            worktree,
            recorded: RecordedTools::default(),
        }
    }

    /// What the double is sent over a shell for a call of `tool_name` on this harness's worktree.
    fn shell_command(&self, tool_name: &str, args: serde_json::Value) -> String {
        format!("{} {tool_name} {args}", self.worktree.path().display())
    }

    async fn call(
        &self,
        tool_name: &str,
        args: serde_json::Value,
    ) -> tddy_service_interface::proto::exec_tools::ExecuteToolResponse {
        let req = ExecuteToolRequest {
            session_id: SESSION_ID.to_string(),
            tool_name: tool_name.to_string(),
            args_json: args.to_string(),
            ..Default::default()
        };
        self.tools
            .run_exec_tool_locally(&req, self.sessions.path(), self.worktree.path(), ALICE)
            .await
    }
}

#[tokio::test]
async fn unsandboxed_workspace_shell_tool_runs_through_the_users_shell_not_in_process() {
    // Given — an unsandboxed workspace session whose OS user is brokered through a user shell
    let port = RecordingShell::new("alice");
    let harness = Harness::new(Arc::new(FixedUserShell {
        result: Ok(Some(Arc::new(port.clone()))),
    }));
    let expected_cmd = harness.shell_command("Shell", serde_json::json!({ "command": "whoami" }));
    port.answers(&expected_cmd, ExecOutput::succeeded("alice\n"));

    // When — Shell executes `whoami`
    let response = harness
        .call("Shell", serde_json::json!({ "command": "whoami" }))
        .await;

    // Then — the command ran through alice's shell and returned alice's output
    assert!(
        !response.is_error,
        "Shell over user shell must succeed: {}",
        response.error_message
    );
    assert_eq!(response.result_json, "alice\n");
    assert_eq!(port.commands_run(), vec![expected_cmd]);
}

#[tokio::test]
async fn unsandboxed_workspace_read_and_write_tools_run_through_the_users_shell() {
    // Given — a host worktree containing a local-only sentinel file, and a user shell for alice
    let port = RecordingShell::new("alice");
    let harness = Harness::new(Arc::new(FixedUserShell {
        result: Ok(Some(Arc::new(port.clone()))),
    }));
    std::fs::write(
        harness.worktree.path().join("notes.txt"),
        "DAEMON_LOCAL_BYTES",
    )
    .expect("seed host file");
    let read_cmd = harness.shell_command("Read", serde_json::json!({ "path": "notes.txt" }));
    port.answers(&read_cmd, ExecOutput::succeeded("ALICE_USER_BYTES"));
    port.answers_containing(" Write ", ExecOutput::succeeded(""));

    // When — Read and Write run on the workspace session
    let read_resp = harness
        .call("Read", serde_json::json!({ "path": "notes.txt" }))
        .await;
    let write_resp = harness
        .call(
            "Write",
            serde_json::json!({ "path": "notes.txt", "contents": "UPDATED_BY_ALICE" }),
        )
        .await;

    // Then — Read returned alice's bytes, Write travelled through alice's shell, and the daemon's
    // own local file was never overwritten in-process
    assert!(
        !read_resp.is_error,
        "Read failed: {}",
        read_resp.error_message
    );
    assert_eq!(read_resp.result_json, "ALICE_USER_BYTES");
    assert!(
        !write_resp.is_error,
        "Write failed: {}",
        write_resp.error_message
    );
    assert_eq!(
        std::fs::read_to_string(harness.worktree.path().join("notes.txt")).expect("read host"),
        "DAEMON_LOCAL_BYTES",
        "daemon must never write to the host worktree in-process when a user shell is configured"
    );
    assert!(
        port.commands_run().iter().any(|c| c.contains(" Write ")),
        "Write must execute through the user shell: {:?}",
        port.commands_run()
    );
}

#[tokio::test]
async fn unsandboxed_workspace_tool_fails_closed_when_user_shell_resolution_is_refused() {
    // Given — a supervised host that refuses to resolve the session's OS user
    let harness = Harness::new(Arc::new(FixedUserShell {
        result: Err("cannot resolve OS user on supervised host".to_string()),
    }));
    std::fs::write(harness.worktree.path().join("secret.txt"), "DAEMON_SECRET")
        .expect("seed host file");

    // When — Read is invoked
    let response = harness
        .call("Read", serde_json::json!({ "path": "secret.txt" }))
        .await;

    // Then — the call is refused and never falls back to reading the local file
    assert!(response.is_error, "refused user shell must fail the tool");
    assert!(
        response
            .error_message
            .contains("cannot resolve OS user on supervised host"),
        "error should explain the refusal: {}",
        response.error_message
    );
    assert!(!response.result_json.contains("DAEMON_SECRET"));
}

#[tokio::test]
async fn unsandboxed_workspace_tool_does_not_fall_back_to_local_when_user_shell_is_unreachable() {
    // Given — a user shell whose supervisor socket cannot be reached, plus a local file
    let port = RecordingShell::new("alice");
    port.is_unreachable("supervisor socket gone");
    let harness = Harness::new(Arc::new(FixedUserShell {
        result: Ok(Some(Arc::new(port))),
    }));
    std::fs::write(harness.worktree.path().join("secret.txt"), "DAEMON_SECRET")
        .expect("seed host file");

    // When — Read is invoked
    let response = harness
        .call("Read", serde_json::json!({ "path": "secret.txt" }))
        .await;

    // Then — the transport failure is returned and the local file is never read
    assert!(
        response.is_error,
        "unreachable user shell must fail the tool"
    );
    assert!(
        response.error_message.contains("supervisor socket gone"),
        "error should carry the transport refusal: {}",
        response.error_message
    );
    assert!(!response.result_json.contains("DAEMON_SECRET"));
}

#[tokio::test]
async fn unsandboxed_workspace_lsp_tool_is_sent_over_the_users_shell_rather_than_running_as_daemon()
{
    // Given — a cross-user supervised session routed through the user shell
    let port = RecordingShell::new("alice");
    let harness = Harness::new(Arc::new(FixedUserShell {
        result: Ok(Some(Arc::new(port.clone()))),
    }));
    let expected_cmd = harness.shell_command("ReadLints", serde_json::json!({}));
    port.answers(&expected_cmd, ExecOutput::succeeded(""));

    // When — an LSP tool is requested
    let response = harness.call("ReadLints", serde_json::json!({})).await;

    // Then — it went to alice's shell, and nothing ran on the daemon's own files
    assert!(!response.is_error, "{}", response.error_message);
    assert_eq!(port.commands_run(), vec![expected_cmd]);
    assert_eq!(harness.recorded.local_roots(), Vec::<PathBuf>::new());
}

#[tokio::test]
async fn a_local_tool_call_is_refused_and_runs_nothing_on_a_host_without_exec_tools() {
    // Given — a host given no exec tools, and a local session
    let harness = Harness::given(
        None,
        Arc::new(FixedUserShell { result: Ok(None) }),
        None,
        None,
    );

    // When — Write would create a file
    let response = harness
        .call(
            "Write",
            serde_json::json!({ "path": "ran-here", "contents": "" }),
        )
        .await;

    // Then
    assert!(response.is_error);
    assert_eq!(
        response.error_message,
        "this host has no exec tools installed, so Write cannot run"
    );
    assert!(!harness.worktree.path().join("ran-here").exists());
}

#[cfg(unix)]
#[tokio::test]
async fn a_local_tool_call_over_a_worktree_path_that_is_not_utf8_is_given_the_empty_root() {
    use std::os::unix::ffi::OsStrExt;

    // Given — a local session whose checkout's path is not UTF-8
    let harness = Harness::new(Arc::new(FixedUserShell { result: Ok(None) }));
    let checkout = std::path::Path::new(std::ffi::OsStr::from_bytes(b"/checkouts/\xff"));
    let req = ExecuteToolRequest {
        session_id: SESSION_ID.to_string(),
        tool_name: "Read".to_string(),
        args_json: serde_json::json!({ "path": "notes.txt" }).to_string(),
        ..Default::default()
    };

    // When
    harness
        .tools
        .run_exec_tool_locally(&req, harness.sessions.path(), checkout, ALICE)
        .await;

    // Then — the tool is not run over the real path: it is given the empty root, and fails there
    assert_eq!(harness.recorded.local_roots(), vec![PathBuf::new()]);
}

#[cfg(unix)]
fn current_os_user() -> String {
    tddy_testing_commons::os_user::this_os_user().name
}

#[test]
fn backend_user_tool_shells_returns_none_for_forked_worker_and_same_user_under_supervisor() {
    // Given — an unsupervised backend and a supervised backend queried for this process's own user
    let forked =
        BackendUserToolShells::new(SpawnBackendChoice::ForkedWorker, tddy_fs_testing::disk_fs());
    let supervised = BackendUserToolShells::new(
        SpawnBackendChoice::Supervisor {
            socket_path: PathBuf::from("/run/tddy/supervisor.sock"),
        },
        tddy_fs_testing::disk_fs(),
    );

    // When / Then
    assert!(
        forked.shell_for("any-user").expect("forked").is_none(),
        "ForkedWorker keeps the in-process local shell"
    );
    #[cfg(unix)]
    assert!(
        supervised
            .shell_for(&current_os_user())
            .expect("same user under supervisor")
            .is_none(),
        "same user under supervisor needs no brokering"
    );
}

#[cfg(unix)]
#[test]
fn backend_user_tool_shells_returns_os_user_shell_for_different_user_under_supervisor() {
    // Given — a supervised backend queried for a distinct existing OS account
    let other_user = if current_os_user() == "root" {
        "nobody"
    } else {
        "root"
    };
    let supervised = BackendUserToolShells::new(
        SpawnBackendChoice::Supervisor {
            socket_path: PathBuf::from("/run/tddy/supervisor.sock"),
        },
        tddy_fs_testing::disk_fs(),
    );

    // When
    let shell = supervised
        .shell_for(other_user)
        .expect("resolving an existing distinct user must succeed")
        .expect("cross-user supervised call must return an OsUserShell");

    // Then
    assert_eq!(shell.address().name, other_user);
}

#[test]
fn backend_user_tool_shells_refuses_empty_and_unknown_users_under_supervisor() {
    // Given — a supervised backend
    let supervised = BackendUserToolShells::new(
        SpawnBackendChoice::Supervisor {
            socket_path: PathBuf::from("/run/tddy/supervisor.sock"),
        },
        tddy_fs_testing::disk_fs(),
    );

    // When / Then — blank or unresolvable users fail closed
    assert!(
        supervised.shell_for("").is_err(),
        "empty OS user must be refused under supervisor"
    );
    assert!(
        supervised.shell_for("no-such-tddy-user-99999").is_err(),
        "unknown OS user must be refused under supervisor"
    );
}

/// A [`SshShells`] double answering every alias with one shell, recording which it was asked for.
struct RecordingSshShells {
    shell: RecordingShell,
    aliases: Arc<Mutex<Vec<String>>>,
}

impl SshShells for RecordingSshShells {
    fn ssh_shell(&self, alias: &str) -> Arc<dyn RemoteShell> {
        self.aliases.lock().unwrap().push(alias.to_string());
        Arc::new(self.shell.clone())
    }
}

#[tokio::test]
async fn a_tool_call_of_a_session_on_an_ssh_host_is_refused_when_no_ssh_shells_are_installed() {
    // Given — a session on an ssh host, on a host given no ssh shells
    let harness = Harness::of_session_on(
        Some("buildbox"),
        Arc::new(FixedUserShell { result: Ok(None) }),
        None,
    );

    // When — Shell would create a file
    let response = harness
        .call("Shell", serde_json::json!({ "command": "touch ran-here" }))
        .await;

    // Then — refused by name, and nothing ran on the local worktree
    assert!(response.is_error);
    assert_eq!(
        response.error_message,
        format!(
            "session {SESSION_ID}: this host has no ssh shells installed, so a tool cannot run on ssh host buildbox"
        )
    );
    assert!(!harness.worktree.path().join("ran-here").exists());
}

#[tokio::test]
async fn a_tool_call_of_a_session_on_an_ssh_host_runs_on_the_shell_of_its_alias() {
    // Given — a session on an ssh host, on a host whose ssh shells are a double
    let port = RecordingShell::new("alice");
    let aliases = Arc::new(Mutex::new(Vec::new()));
    let harness = Harness::of_session_on(
        Some("buildbox"),
        Arc::new(FixedUserShell { result: Ok(None) }),
        Some(Arc::new(RecordingSshShells {
            shell: port.clone(),
            aliases: Arc::clone(&aliases),
        })),
    );
    let expected_cmd = harness.shell_command("Shell", serde_json::json!({ "command": "whoami" }));
    port.answers(&expected_cmd, ExecOutput::succeeded("alice\n"));

    // When
    let response = harness
        .call("Shell", serde_json::json!({ "command": "whoami" }))
        .await;

    // Then — the alias was asked for and the command ran there
    assert!(!response.is_error, "{}", response.error_message);
    assert_eq!(*aliases.lock().unwrap(), vec!["buildbox".to_string()]);
    assert_eq!(port.commands_run(), vec![expected_cmd]);
}
