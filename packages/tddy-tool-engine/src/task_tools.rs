//! `ListTasks`, `ReadTaskOutput`, `WaitForTask`, `CancelTask`, `GrepTaskOutput`: a project-home
//! session follows its long tasks — its own, its children's, and the start/stop tasks of hosts on
//! its roster — reading their line logs by tail or offset, waiting for them, cancelling them and
//! grepping them. A task on another daemon is reached with `daemon_instance_id`.
//!
//! These tools read the arguments into [`TaskListArgs`] / [`TaskReadArgs`] / [`TaskWaitArgs`] /
//! [`TaskGrepArgs`] — refusing a malformed call naming the field before the port is asked — and the
//! port, the daemon's, applies the scope.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-task-tools.md

use async_trait::async_trait;
use serde_json::{json, Value};
use tddy_worktree_service::session_target::HomeCaller;

use crate::catalog::ToolDef;
use crate::project_home_catalogue::tool_def;
use crate::ToolOutcome;

pub const LIST_TASKS: &str = "ListTasks";
pub const READ_TASK_OUTPUT: &str = "ReadTaskOutput";
pub const WAIT_FOR_TASK: &str = "WaitForTask";
pub const CANCEL_TASK: &str = "CancelTask";
pub const GREP_TASK_OUTPUT: &str = "GrepTaskOutput";

/// The five task tools, in the order the catalog lists them.
pub const TASK_TOOL_NAMES: [&str; 5] = [
    LIST_TASKS,
    READ_TASK_OUTPUT,
    WAIT_FOR_TASK,
    CANCEL_TASK,
    GREP_TASK_OUTPUT,
];

/// The refusal of a port that serves no tasks.
pub const NO_TASKS: &str = "this host serves no task tools";

/// The longest `WaitForTask` waits.
pub const MAX_WAIT_MS: u64 = 10 * 60 * 1000;

/// Lines `ReadTaskOutput` and `WaitForTask` answer by default.
pub const DEFAULT_TAIL: u32 = 50;

/// Whether `name` is one of the five task tools.
pub fn is_task_tool(name: &str) -> bool {
    TASK_TOOL_NAMES.contains(&name)
}

/// `ListTasks`'s filters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TaskListArgs {
    pub kind_prefix: Option<String>,
    pub host_id: Option<String>,
    pub session_id: Option<String>,
    /// `pending`, `running`, `completed`, `failed`, `cancelled`.
    pub states: Vec<String>,
    pub daemon_instance_id: Option<String>,
}

/// Which window of a log `ReadTaskOutput` answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskReadWindow {
    Tail(u32),
    From { offset: u64, limit: u32 },
}

/// `ReadTaskOutput`'s arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskReadArgs {
    pub task_id: String,
    pub window: TaskReadWindow,
    pub daemon_instance_id: Option<String>,
}

/// `WaitForTask`'s arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskWaitArgs {
    pub task_id: String,
    pub timeout_ms: u64,
    pub tail: u32,
    pub daemon_instance_id: Option<String>,
}

/// `GrepTaskOutput`'s arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskGrepArgs {
    pub task_id: String,
    pub pattern: String,
    pub case_insensitive: bool,
    pub context_lines: u32,
    pub max_matches: u32,
    pub daemon_instance_id: Option<String>,
}

/// The five tools' definitions.
pub fn task_tool_defs() -> Vec<ToolDef> {
    let host = json!({ "type": "string", "description": "The daemon holding the task, as StartHost answered it; omit for this host." });
    vec![
        tool_def(
            LIST_TASKS,
            "List the tasks you may follow: your own, your child sessions', and the start/stop tasks of hosts on your hosts roster. Filter by kind prefix (e.g. host_), host id, session id and state.",
            json!({
                "type": "object",
                "properties": {
                    "kind_prefix": { "type": "string" },
                    "host_id": { "type": "string" },
                    "session_id": { "type": "string" },
                    "states": { "type": "array", "items": { "type": "string", "enum": ["pending", "running", "completed", "failed", "cancelled"] } },
                    "daemon_instance_id": host
                }
            }),
        ),
        tool_def(
            READ_TASK_OUTPUT,
            "Read a task's state and its log lines: the last `tail` lines (default 50), or `limit` lines from `from_offset`. Answers next_offset to page on or follow from.",
            json!({
                "type": "object",
                "properties": {
                    "task_id": { "type": "string" },
                    "tail": { "type": "integer", "minimum": 1, "maximum": 2000 },
                    "from_offset": { "type": "integer", "minimum": 0 },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 2000 },
                    "daemon_instance_id": host
                },
                "required": ["task_id"]
            }),
        ),
        tool_def(
            WAIT_FOR_TASK,
            "Wait until a task ends (at most timeout_ms, default and cap 10 minutes); answers its end state and last lines, or finished: false with the offset to resume from.",
            json!({
                "type": "object",
                "properties": {
                    "task_id": { "type": "string" },
                    "timeout_ms": { "type": "integer", "minimum": 1, "maximum": MAX_WAIT_MS },
                    "tail": { "type": "integer", "minimum": 1, "maximum": 2000 },
                    "daemon_instance_id": host
                },
                "required": ["task_id"]
            }),
        ),
        tool_def(
            CANCEL_TASK,
            "Cancel a task you may follow.",
            json!({
                "type": "object",
                "properties": { "task_id": { "type": "string" }, "daemon_instance_id": host },
                "required": ["task_id"]
            }),
        ),
        tool_def(
            GREP_TASK_OUTPUT,
            "Search a task's log with a regular expression; answers matching lines with context_lines (≤ 20) around each, at most max_matches (default 50, ≤ 500), and truncated when more matched.",
            json!({
                "type": "object",
                "properties": {
                    "task_id": { "type": "string" },
                    "pattern": { "type": "string" },
                    "case_insensitive": { "type": "boolean" },
                    "context_lines": { "type": "integer", "minimum": 0, "maximum": 20 },
                    "max_matches": { "type": "integer", "minimum": 1, "maximum": 500 },
                    "daemon_instance_id": host
                },
                "required": ["task_id", "pattern"]
            }),
        ),
    ]
}

/// What the task tools run on; the daemon's port applies the scope. Every method refuses with
/// [`NO_TASKS`] until a port serves it.
#[async_trait]
pub trait TaskToolPort: Send + Sync {
    async fn list_tasks(&self, home: &HomeCaller, args: TaskListArgs) -> Result<Value, String> {
        let _ = (home, args);
        Err(NO_TASKS.to_string())
    }

    async fn read_task_output(
        &self,
        home: &HomeCaller,
        args: TaskReadArgs,
    ) -> Result<Value, String> {
        let _ = (home, args);
        Err(NO_TASKS.to_string())
    }

    async fn wait_for_task(&self, home: &HomeCaller, args: TaskWaitArgs) -> Result<Value, String> {
        let _ = (home, args);
        Err(NO_TASKS.to_string())
    }

    async fn cancel_task(
        &self,
        home: &HomeCaller,
        task_id: String,
        daemon_instance_id: Option<String>,
    ) -> Result<Value, String> {
        let _ = (home, task_id, daemon_instance_id);
        Err(NO_TASKS.to_string())
    }

    async fn grep_task_output(
        &self,
        home: &HomeCaller,
        args: TaskGrepArgs,
    ) -> Result<Value, String> {
        let _ = (home, args);
        Err(NO_TASKS.to_string())
    }
}

/// Read `args_json` for `tool_name` and run it on `port`.
pub async fn execute_task_tool(
    port: &dyn TaskToolPort,
    home: &HomeCaller,
    tool_name: &str,
    args_json: &str,
) -> ToolOutcome {
    let _ = (port, home, tool_name, args_json);
    todo!("TODO(task-tools): implement")
}

/// `ReadTaskOutput`'s arguments from its JSON; refuses `tail` with `from_offset`, and a missing `task_id`.
pub fn read_args_of(args: &Value) -> Result<TaskReadArgs, String> {
    let _ = args;
    todo!("TODO(task-tools): implement")
}

/// `WaitForTask`'s arguments from its JSON; refuses a `timeout_ms` above [`MAX_WAIT_MS`].
pub fn wait_args_of(args: &Value) -> Result<TaskWaitArgs, String> {
    let _ = args;
    todo!("TODO(task-tools): implement")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_task_output_defaults_to_the_last_fifty_lines() {
        // When
        let args = read_args_of(&json!({ "task_id": "t-1" })).expect("valid");

        // Then
        assert_eq!(args.window, TaskReadWindow::Tail(DEFAULT_TAIL));
    }

    #[test]
    fn read_task_output_refuses_tail_together_with_from_offset() {
        // When
        let refused = read_args_of(&json!({ "task_id": "t-1", "tail": 10, "from_offset": 4 }));

        // Then
        let reason = refused.expect_err("both windows at once");
        assert!(
            reason.contains("tail") && reason.contains("from_offset"),
            "{reason}"
        );
    }

    #[test]
    fn read_task_output_refuses_a_call_without_a_task_id() {
        // When
        let refused = read_args_of(&json!({ "tail": 10 }));

        // Then
        assert!(refused.expect_err("no task").contains("task_id"));
    }

    #[test]
    fn wait_for_task_refuses_a_timeout_above_the_cap() {
        // When
        let refused = wait_args_of(&json!({ "task_id": "t-1", "timeout_ms": MAX_WAIT_MS + 1 }));

        // Then
        assert!(refused.expect_err("above the cap").contains("timeout_ms"));
    }

    #[test]
    fn the_five_task_tools_are_listed_in_catalog_order() {
        // When
        let names: Vec<String> = task_tool_defs().into_iter().map(|d| d.name).collect();

        // Then
        assert_eq!(names, TASK_TOOL_NAMES.map(String::from).to_vec());
    }
}
