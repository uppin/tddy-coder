//! The daemon's task tools: `TaskToolPort` over the shared `Tasks` port, scoped to what a caller
//! may follow — its own tasks, its children's (sessions whose changeset names it as their
//! `orchestrator_session_id`, and sessions bound to its work items), and the start/stop tasks of
//! hosts on its roster. A call naming another daemon is forwarded to it.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-task-tools.md

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tddy_host_service::peer_forwarding::PeerForwarding;

use async_trait::async_trait;
use serde_json::{json, Value};
use tddy_rpc::Status;
use tddy_service_interface::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_task_api::api::{TaskFilter, TaskHandle, TaskState, TaskStatus, Tasks, LABEL_HOST};
use tddy_task_handle::task_log::{GrepQuery, LogLine, LogStream};
use tddy_tool_engine_api::api::exec_tool::EXEC_TOOL_SERVICE;
use tddy_tool_engine_contract::ToolOutcome;
use tddy_tool_engine_session_tools::target_host::target_daemon_instance_id;
use tddy_tool_engine_session_tools::task_tools::{
    execute_task_tool, TaskGrepArgs, TaskListArgs, TaskReadArgs, TaskReadWindow, TaskToolPort,
    TaskWaitArgs,
};
use tddy_worktree_service_rules::session_target::HomeCaller;

/// Whether a caller may follow a task.
#[async_trait]
pub trait TaskScope: Send + Sync {
    async fn visible(&self, home: &HomeCaller, task: &TaskHandle) -> bool;
}

pub use crate::api::RosterHostIds;

/// The scope over a sessions dir and the caller's roster.
pub struct SessionTaskScope {
    fs: Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: PathBuf,
    roster: Arc<dyn RosterHostIds>,
}

impl SessionTaskScope {
    pub fn new(
        fs: Arc<dyn tddy_fs_contract::Fs>,
        sessions_base: PathBuf,
        roster: Arc<dyn RosterHostIds>,
    ) -> Self {
        Self {
            fs,
            sessions_base,
            roster,
        }
    }
}

#[async_trait]
impl TaskScope for SessionTaskScope {
    async fn visible(&self, home: &HomeCaller, task: &TaskHandle) -> bool {
        // The caller's own task.
        if task.session_id == home.session_id {
            return true;
        }
        // A task of a child session: one whose changeset names the caller as its orchestrator.
        // A missing or unreadable changeset means the session is not a child — not an error.
        let child_dir = tddy_changeset_format::session_lifecycle::unified_session_dir_path(
            &self.sessions_base,
            &task.session_id,
        );
        if let Ok(changeset) =
            tddy_changeset_api::api::store::read_changeset_on(self.fs.as_ref(), &child_dir)
        {
            if changeset.orchestrator_session_id.as_deref() == Some(home.session_id.as_str()) {
                return true;
            }
        }
        // A lifecycle task of a host on the caller's roster — and only a lifecycle task, so the
        // roster does not become a key to unrelated work.
        if task.kind == tddy_host_service::host_lifecycle::HOST_START_TASK_KIND
            || task.kind == tddy_host_service::host_lifecycle::HOST_STOP_TASK_KIND
        {
            if let Some(host) = task.labels().get(LABEL_HOST) {
                return self
                    .roster
                    .host_ids(&home.session_id)
                    .await
                    .iter()
                    .any(|id| id == host);
            }
        }
        false
    }
}

/// Forwards a task tool call to the daemon holding the task.
#[async_trait]
pub trait TaskToolPeers: Send + Sync {
    async fn forward(
        &self,
        daemon_instance_id: &str,
        home: &HomeCaller,
        tool_name: &str,
        args_json: &str,
    ) -> ToolOutcome;
}

/// The task tools of this daemon.
pub struct DaemonTaskTools {
    registry: Arc<dyn Tasks>,
    scope: Arc<dyn TaskScope>,
    local_instance_id: String,
    peers: Option<Arc<dyn TaskToolPeers>>,
}

impl DaemonTaskTools {
    pub fn new(
        registry: Arc<dyn Tasks>,
        scope: Arc<dyn TaskScope>,
        local_instance_id: impl Into<String>,
    ) -> Self {
        Self {
            registry,
            scope,
            local_instance_id: local_instance_id.into(),
            peers: None,
        }
    }

    /// Forward calls naming another daemon through `peers`.
    #[must_use]
    pub fn with_peers(mut self, peers: Arc<dyn TaskToolPeers>) -> Self {
        self.peers = Some(peers);
        self
    }

    /// Run `tool_name` for `home`: forwarded when `args_json` names another daemon, served here otherwise.
    pub async fn run(&self, home: &HomeCaller, tool_name: &str, args_json: &str) -> ToolOutcome {
        let daemon = serde_json::from_str::<Value>(args_json)
            .ok()
            .and_then(|args| {
                args.get("daemon_instance_id")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .filter(|daemon| !daemon.is_empty());
        if let Some(daemon) = daemon {
            if daemon != self.local_instance_id {
                return match &self.peers {
                    Some(peers) => peers.forward(&daemon, home, tool_name, args_json).await,
                    None => {
                        let message = format!(
                            "task tool {tool_name} names daemon {daemon}, which this daemon \
                             cannot reach: no peer to forward to"
                        );
                        ToolOutcome {
                            result_json: json!({ "error": message }).to_string(),
                            is_error: true,
                            error_message: message,
                            job_id: String::new(),
                            job_running: false,
                        }
                    }
                };
            }
        }
        execute_task_tool(self, home, tool_name, args_json).await
    }

    /// The task `task_id` names when it is one of `home`'s tasks. Anything else — a task outside
    /// the scope, or no task at all — is refused naming the task, not a missing-task error.
    async fn scoped(&self, home: &HomeCaller, task_id: &str) -> Result<Arc<TaskHandle>, String> {
        match self.registry.get_by_str(task_id).await {
            Some(handle) if self.scope.visible(home, &handle).await => Ok(handle),
            _ => Err(format!("task {task_id} is not one of this session's tasks")),
        }
    }
}

/// The lifecycle state `status` answers as.
pub(in crate::exec_tool) fn status_name(status: &TaskStatus) -> &'static str {
    match status {
        TaskStatus::Pending => "pending",
        TaskStatus::Running => "running",
        TaskStatus::Completed { .. } => "completed",
        TaskStatus::Failed { .. } => "failed",
        TaskStatus::Cancelled => "cancelled",
    }
}

/// The stream a log line answers as.
fn stream_name(stream: LogStream) -> &'static str {
    match stream {
        LogStream::Stdout => "stdout",
        LogStream::Stderr => "stderr",
        LogStream::Info => "info",
    }
}

/// One log line as the tools answer it.
fn line_json(line: &LogLine) -> Value {
    json!({
        "offset": line.offset,
        "stream": stream_name(line.stream),
        "text": line.text,
    })
}

/// One task as the tools answer it.
fn task_json(handle: &TaskHandle) -> Value {
    let status = handle.status();
    let mut task = json!({
        "task_id": handle.id.0,
        "kind": handle.kind,
        "status": status_name(&status),
        "session_id": handle.session_id,
        "created_unix_ms": handle.created_unix_ms,
        "log_next_offset": handle.log().map(|log| log.next_offset()).unwrap_or(0),
    });
    if let TaskStatus::Completed {
        exit_code: Some(exit_code),
    } = status
    {
        task["exit_code"] = json!(exit_code);
    }
    if let Some(host) = handle.labels().get(LABEL_HOST) {
        task["host_id"] = json!(host);
    }
    if let Some(finished_unix_ms) = handle.finished_unix_ms() {
        task["finished_unix_ms"] = json!(finished_unix_ms);
    }
    task
}

/// The `states` filter entry `state` names.
fn task_state_of(state: &str) -> Option<TaskState> {
    match state {
        "pending" => Some(TaskState::Pending),
        "running" => Some(TaskState::Running),
        "completed" => Some(TaskState::Completed),
        "failed" => Some(TaskState::Failed),
        "cancelled" => Some(TaskState::Cancelled),
        _ => None,
    }
}

#[async_trait]
impl TaskToolPort for DaemonTaskTools {
    async fn list_tasks(&self, home: &HomeCaller, args: TaskListArgs) -> Result<Value, String> {
        let filter = TaskFilter {
            kind_prefix: args.kind_prefix,
            host: args.host_id,
            session_id: args.session_id,
            states: args
                .states
                .iter()
                .filter_map(|state| task_state_of(state))
                .collect(),
        };
        let mut tasks = Vec::new();
        for handle in self.registry.list_matching(&filter).await {
            if self.scope.visible(home, &handle).await {
                tasks.push(task_json(&handle));
            }
        }
        Ok(json!({ "tasks": tasks }))
    }

    async fn read_task_output(
        &self,
        home: &HomeCaller,
        args: TaskReadArgs,
    ) -> Result<Value, String> {
        let handle = self.scoped(home, &args.task_id).await?;
        let task = task_json(&handle);
        let Some(log) = handle.log() else {
            return Ok(json!({
                "task": task,
                "lines": [],
                "first_offset": 0,
                "next_offset": 0,
                "truncated_before": false,
            }));
        };
        let page = match &args.window {
            TaskReadWindow::Tail(tail) => log.tail(*tail as usize),
            TaskReadWindow::From { offset, limit } => log.read(*offset, *limit as usize),
        };
        Ok(json!({
            "task": task,
            "lines": page.lines.iter().map(line_json).collect::<Vec<_>>(),
            "first_offset": page.first_offset,
            "next_offset": page.next_offset,
            "truncated_before": page.truncated_before,
        }))
    }

    async fn wait_for_task(&self, home: &HomeCaller, args: TaskWaitArgs) -> Result<Value, String> {
        let handle = self.scoped(home, &args.task_id).await?;
        let finished = tokio::time::timeout(Duration::from_millis(args.timeout_ms), async {
            let mut watch = handle.status_watch();
            while !handle.status().is_terminal() {
                if watch.changed().await.is_err() {
                    break;
                }
            }
        })
        .await
        .is_ok();
        let last_lines = handle
            .log()
            .map(|log| log.tail(args.tail as usize).lines)
            .unwrap_or_default()
            .iter()
            .map(line_json)
            .collect::<Vec<_>>();
        if finished {
            Ok(json!({
                "finished": true,
                "task": task_json(&handle),
                "last_lines": last_lines,
            }))
        } else {
            Ok(json!({
                "finished": false,
                "task": task_json(&handle),
                "last_lines": last_lines,
                "next_offset": handle.log().map(|log| log.next_offset()).unwrap_or(0),
            }))
        }
    }

    async fn cancel_task(
        &self,
        home: &HomeCaller,
        task_id: String,
        daemon_instance_id: Option<String>,
    ) -> Result<Value, String> {
        // A remote `daemon_instance_id` never reaches here: `run` forwards it before the port is
        // asked.
        let _ = daemon_instance_id;
        let handle = self.scoped(home, &task_id).await?;
        let cancelled = self.registry.cancel_task(&handle.id).await;
        Ok(json!({ "cancelled": cancelled, "task": task_json(&handle) }))
    }

    async fn grep_task_output(
        &self,
        home: &HomeCaller,
        args: TaskGrepArgs,
    ) -> Result<Value, String> {
        let handle = self.scoped(home, &args.task_id).await?;
        let Some(log) = handle.log() else {
            return Ok(json!({ "matches": [], "truncated": false }));
        };
        let found = log
            .grep(&GrepQuery {
                pattern: args.pattern,
                case_insensitive: args.case_insensitive,
                context_lines: args.context_lines,
                max_matches: args.max_matches,
            })
            .map_err(|e| e.to_string())?;
        Ok(json!({
            "matches": found.matches.iter().map(|m| json!({
                "offset": m.line.offset,
                "text": m.line.text,
                "before": m.before.iter().map(line_json).collect::<Vec<_>>(),
                "after": m.after.iter().map(line_json).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "truncated": found.truncated,
        }))
    }
}

impl super::ExecToolRpcHandler {
    /// Serve `req`'s task tool for its project-home caller through the attached `DaemonTaskTools`.
    /// A call naming another daemon is forwarded to it whole, the way every other project-home
    /// tool family forwards its target calls. The transport lives here — not in
    /// `DaemonTaskTools::run`, which forwards between attached registries — because the forward
    /// must carry the caller's session token, which that `run` does not hold.
    pub(super) async fn run_task_tool(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &std::path::Path,
    ) -> Result<ExecuteToolResponse, Status> {
        let local = tddy_daemon_kernel_api::api::daemon_identity::local_instance_id_for_config(
            &self.config,
        );
        if let Some(host) = target_daemon_instance_id(&req.args_json).filter(|host| *host != local)
        {
            let addressed = ExecuteToolRequest {
                daemon_instance_id: host.clone(),
                ..req.clone()
            };
            if let Some(answered) = self
                .peer_routing
                .rpc_served_by_peer(EXEC_TOOL_SERVICE, "ExecuteTool", &host, &addressed)
                .await?
            {
                return Ok(answered);
            }
        }
        let tools = self
            .project_home_host
            .task_tools
            .get()
            .ok_or_else(|| Status::unimplemented("task tools"))?;
        let (home, _role) =
            task_tool_caller(&self.fs, sessions_base, &req.session_id, &req.tool_name)?;
        let outcome = tools.run(&home, &req.tool_name, &req.args_json).await;
        Ok(ExecuteToolResponse {
            result_json: outcome.result_json,
            is_error: outcome.is_error,
            error_message: outcome.error_message,
            job_id: outcome.job_id,
            job_running: outcome.job_running,
        })
    }
}

/// The calling session and its project, with the same gate as
/// [`crate::exec_tool::project_home::caller::project_home_caller`]: a project-home session, or a
/// session spawning conversations calling one of its tools. That function is not visible here, so
/// the gate is repeated rather than reached for through a wider visibility. The host tools share
/// the same gate for their calls.
pub(in crate::exec_tool) fn task_tool_caller(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: &std::path::Path,
    session_id: &str,
    tool_name: &str,
) -> Result<
    (
        HomeCaller,
        tddy_tool_engine_api::api::session_tool_role::SessionToolRole,
    ),
    Status,
> {
    use tddy_tool_engine_api::api::session_tool_role::SessionToolRole;
    use tddy_tool_engine_session_tools::tool_rules::{
        is_conversation_spawner_scoped_tool, is_conversation_spawner_tool,
    };
    let session_dir = tddy_changeset_format::session_lifecycle::unified_session_dir_path(
        sessions_base,
        session_id,
    );
    let metadata =
        tddy_changeset_api::api::session_metadata::read_session_metadata_on(&**fs, &session_dir)
            .map_err(|e| {
                Status::permission_denied(format!(
                    "tool {tool_name} is refused: cannot read session {session_id}'s role ({e})"
                ))
            })?;
    let role = tddy_agent_launch::conversation_spawn::session_tool_role(&metadata);
    match role {
        SessionToolRole::ProjectHome => {}
        SessionToolRole::ConversationSpawner if is_conversation_spawner_tool(tool_name) => {}
        SessionToolRole::ConversationSpawner if is_conversation_spawner_scoped_tool(tool_name) => {}
        _ => {
            return Err(Status::permission_denied(format!(
                "tool {tool_name} is served only to a project-home session"
            )));
        }
    }
    Ok((
        HomeCaller {
            session_id: session_id.to_string(),
            project_id: metadata.project_id,
        },
        role,
    ))
}
