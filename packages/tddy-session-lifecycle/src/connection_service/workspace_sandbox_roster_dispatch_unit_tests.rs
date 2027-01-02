// Test-only: included via `mod` under `#[cfg(test)]`, so the filesystem-port guard reads
// the whole file as test code and the real-disk fixtures below are the tests' fixtures, not
// production I/O.
#![cfg(test)]

use super::*;
use crate::test_util::{test_service, TestDaemon, TEST_TOKEN};
use std::sync::Mutex;
use tddy_daemon_sandbox::api::{
    ToolDispatchOutcome, WorkspaceSandbox, WorkspaceSandboxProvisioner, WorkspaceSandboxSpec,
};
use tddy_sandbox_api::api::SandboxError;
use tddy_service_interface::proto::exec_tools::ExecuteToolResponse;

const PROJECT_ID: &str = "019d105b-ac0f-78d3-9a89-409731145a44";
const JAIL_MARKER: &str = "ran-inside-the-workspace-jail";
const AGENT_ID: &str = "reviewer";

/// A jail that records what it ran and touches no filesystem, so an unchanged host worktree is
/// proof the call never reached the host tool engine.
#[derive(Default)]
pub(super) struct RecordingSandbox {
    tools: Mutex<Vec<String>>,
    conversations: Mutex<Vec<String>>,
}

impl RecordingSandbox {
    fn tools(&self) -> Vec<String> {
        self.tools.lock().unwrap().clone()
    }

    /// The `conversation_id` each call arrived with, in order.
    pub(super) fn conversations(&self) -> Vec<String> {
        self.conversations.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl WorkspaceSandbox for RecordingSandbox {
    async fn execute_tool(&self, req: &ExecuteToolRequest) -> ToolDispatchOutcome {
        self.tools.lock().unwrap().push(req.tool_name.clone());
        self.conversations
            .lock()
            .unwrap()
            .push(req.conversation_id.clone());
        ToolDispatchOutcome::Ran(ExecuteToolResponse {
            result_json: serde_json::json!({ "marker": JAIL_MARKER }).to_string(),
            is_error: false,
            error_message: String::new(),
            job_id: String::new(),
            job_running: false,
        })
    }

    fn stop(&self) {}
}

#[derive(Default)]
struct RecordingProvisioner {
    sandbox: Arc<RecordingSandbox>,
}

#[async_trait::async_trait]
impl WorkspaceSandboxProvisioner for RecordingProvisioner {
    async fn provision(
        &self,
        _spec: &WorkspaceSandboxSpec,
    ) -> Result<Arc<dyn WorkspaceSandbox>, SandboxError> {
        Ok(Arc::clone(&self.sandbox) as Arc<dyn WorkspaceSandbox>)
    }
}

fn run_git(cwd: &Path, args: &[&str]) {
    let status = tddy_workspace_bins::git_stub::command()
        .args(args)
        .current_dir(cwd)
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "t@t.com")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "t@t.com")
        .status()
        .unwrap_or_else(|e| panic!("git {args:?} failed to run: {e}"));
    assert!(status.success(), "git {args:?} must succeed in {cwd:?}");
}

fn a_git_repo_with_origin() -> tempfile::TempDir {
    let repo = tempfile::tempdir().expect("repo tempdir");
    let path = repo.path();
    run_git(path, &["init", "-q", "-b", "main"]);
    run_git(path, &["config", "user.email", "t@t.com"]);
    run_git(path, &["config", "user.name", "Test"]);
    run_git(path, &["commit", "-q", "--allow-empty", "-m", "init"]);
    run_git(path, &["remote", "add", "origin", path.to_str().unwrap()]);
    run_git(path, &["push", "-q", "-u", "origin", "main"]);
    repo
}

/// A sandboxed workspace session, plus the jail standing in for its confinement.
pub(super) struct SeededWorkspace {
    pub(super) service: TestDaemon,
    pub(super) sandbox: Arc<RecordingSandbox>,
    pub(super) session_id: String,
    session_dir: PathBuf,
    pub(super) worktree: PathBuf,
    _repo: tempfile::TempDir,
    sessions: tempfile::TempDir,
}

pub(super) async fn a_sandboxed_workspace_session(sandbox: bool) -> SeededWorkspace {
    let repo = a_git_repo_with_origin();
    let sessions = tempfile::tempdir().expect("sessions tempdir");
    crate::project_storage::write_projects_on(
        &tddy_fs_testing::DiskFs,
        &sessions.path().join("projects"),
        &[crate::project_storage::ProjectData {
            project_id: PROJECT_ID.to_string(),
            name: "workspace-sandbox-roster".to_string(),
            git_url: String::new(),
            main_repo_path: repo.path().display().to_string(),
            main_branch_ref: None,
            remote_name: None,
            host_repo_paths: Default::default(),
            accounts: Vec::new(),
            local_gh: false,
            home_session_id: None,
            orchestrator_defaults: None,
            lifecycle: Default::default(),
        }],
    )
    .expect("register project");

    let provisioner = Arc::new(RecordingProvisioner::default());
    let sandbox_double = Arc::clone(&provisioner.sandbox);
    let service = test_service(
        tddy_fs_testing::disk_fs(),
        sessions.path().to_path_buf(),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_workspace_sandbox_provisioner(provisioner as Arc<dyn WorkspaceSandboxProvisioner>)
    .with_host_git(tddy_git_testing::repo_git())
    .with_session_tools(
        crate::connection_service::session_tools_double::RecordedTools::default()
            .as_session_tools(),
    );

    let started = service
        .start_session(Request::direct(StartSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            session_type: "workspace".to_string(),
            project_id: PROJECT_ID.to_string(),
            sandbox,
            ..Default::default()
        }))
        .await
        .expect("a workspace session must start")
        .into_inner();

    let session_dir = unified_session_dir_path(sessions.path(), &started.session_id);
    let worktree = PathBuf::from(
        tddy_core::read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir)
            .expect("session metadata")
            .repo_path
            .expect("workspace worktree"),
    );

    SeededWorkspace {
        service,
        sandbox: sandbox_double,
        session_id: started.session_id,
        session_dir,
        worktree,
        _repo: repo,
        sessions,
    }
}

impl SeededWorkspace {
    /// Where this daemon keeps its sessions.
    pub(super) fn sessions_base(&self) -> &Path {
        self.sessions.path()
    }

    /// How a roster agent this daemon serves locally reaches the session's files.
    fn agent_codebase_access(&self) -> tddy_discovery_api::api::subagent::CodebaseAccess {
        self.service.agent_roster().local_agent_codebase_access(
            &self.session_id,
            &self.session_dir,
            AGENT_ID,
            TEST_TOKEN,
        )
    }

    /// One tool call as the agent's loop drives it: the tool name and args handed to the
    /// managed dispatch [`Self::agent_codebase_access`] holds, answered through the
    /// interface's own result parser. The same call the discovery crate's loop methods run
    /// on the `Managed` variant, driven here through the interface crate so this test names
    /// no implementation.
    async fn agent_tool_call(
        &self,
        tool_name: &str,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, tddy_discovery_api::api::subagent::SubagentError> {
        let tddy_discovery_api::api::subagent::CodebaseAccess::Managed(dispatch) =
            self.agent_codebase_access()
        else {
            panic!("a roster agent this daemon serves locally holds managed access");
        };
        tddy_discovery_api::api::subagent::CodebaseAccess::parse_dispatch_result(
            &dispatch(tool_name.to_string(), args).await,
        )
    }
}

/// A specialized agent seeded on the codebase host runs its loop here, so a jail that confined
/// only the remote `ExecuteTool` callers would leave the agent writing the bare host —
/// the larger hole of the two, because the agent's loop is the thing that decides what to write.
#[tokio::test]
async fn a_roster_agents_mutation_on_a_sandboxed_workspace_session_goes_through_the_jail() {
    // Given
    let workspace = a_sandboxed_workspace_session(true).await;

    // When
    let result = workspace
        .agent_tool_call(
            "Write",
            serde_json::json!({ "path": "agent-wrote.txt", "contents": "from the agent" }),
        )
        .await
        .expect("the agent's write must be answered");

    // Then
    assert_eq!(
        result.get("marker").and_then(|v| v.as_str()),
        Some(JAIL_MARKER)
    );
    assert_eq!(workspace.sandbox.tools(), vec!["Write".to_string()]);
    assert!(
        !workspace.worktree.join("agent-wrote.txt").exists(),
        "the host tool engine must not have run: the jail owns this write"
    );
}

/// `Shell` is the agent tool with no path argument to check, so it is the one that most needs
/// the kernel boundary rather than the tool engine's own.
#[tokio::test]
async fn a_roster_agents_shell_on_a_sandboxed_workspace_session_goes_through_the_jail() {
    // Given
    let workspace = a_sandboxed_workspace_session(true).await;

    // When
    let result = workspace
        .agent_tool_call(
            "Shell",
            serde_json::json!({ "command": "echo hi", "block_until_ms": 5_000 }),
        )
        .await
        .expect("the agent's shell must be answered");

    // Then
    assert_eq!(
        result.get("marker").and_then(|v| v.as_str()),
        Some(JAIL_MARKER)
    );
    assert_eq!(workspace.sandbox.tools(), vec!["Shell".to_string()]);
}

/// The control: on an unsandboxed workspace session the agent still reaches the host worktree
/// directly, so the assertions above are about the sandbox flag and not about roster agents.
#[tokio::test]
async fn a_roster_agents_mutation_on_an_unsandboxed_workspace_session_reaches_the_host_worktree() {
    // Given
    let workspace = a_sandboxed_workspace_session(false).await;

    // When
    workspace
        .agent_tool_call(
            "Write",
            serde_json::json!({ "path": "agent-wrote.txt", "contents": "from the agent" }),
        )
        .await
        .expect("the agent's write must be answered");

    // Then
    assert_eq!(workspace.sandbox.tools(), Vec::<String>::new());
    assert_eq!(
        std::fs::read_to_string(workspace.worktree.join("agent-wrote.txt"))
            .expect("an unsandboxed agent writes straight to the worktree"),
        "from the agent"
    );
}
