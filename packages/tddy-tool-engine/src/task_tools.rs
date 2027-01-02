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
use tddy_worktree_service_rules::session_target::HomeCaller;

use tddy_tool_engine_contract::{ToolDef, ToolOutcome};
use tddy_tool_engine_session_tools::tool_def::tool_def;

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

/// Run one of the five task tools for `home`. A malformed argument — a missing `task_id`, a
/// `tail` together with a `from_offset`, a `timeout_ms` above the cap — is refused naming it,
/// and the port is not asked.
pub async fn execute_task_tool(
    port: &dyn TaskToolPort,
    home: &HomeCaller,
    tool_name: &str,
    args_json: &str,
) -> ToolOutcome {
    match answer(port, home, tool_name, args_json).await {
        Ok(value) => ToolOutcome::ok(value.to_string()),
        Err(message) => ToolOutcome::err(format!("{tool_name}: {message}")),
    }
}

/// The JSON `tool_name` answers for `args_json`, from the port.
async fn answer(
    port: &dyn TaskToolPort,
    home: &HomeCaller,
    tool_name: &str,
    args_json: &str,
) -> Result<Value, String> {
    if !is_task_tool(tool_name) {
        return Err(format!("unknown task tool: {tool_name}"));
    }
    let args: Value =
        serde_json::from_str(args_json).map_err(|e| format!("invalid args_json: {e}"))?;
    match tool_name {
        LIST_TASKS => {
            let list = list_args_of(&args)?;
            port.list_tasks(home, list).await
        }
        READ_TASK_OUTPUT => {
            let read = read_args_of(&args)?;
            port.read_task_output(home, read).await
        }
        WAIT_FOR_TASK => {
            let wait = wait_args_of(&args)?;
            port.wait_for_task(home, wait).await
        }
        CANCEL_TASK => {
            let task_id = task_id_argument(&args)?;
            let daemon_instance_id = daemon_argument(&args)?;
            port.cancel_task(home, task_id, daemon_instance_id).await
        }
        _ => {
            let grep = grep_args_of(&args)?;
            port.grep_task_output(home, grep).await
        }
    }
}

/// `ListTasks`'s arguments from its JSON; refuses a `states` entry that is not a known state.
fn list_args_of(args: &Value) -> Result<TaskListArgs, String> {
    const STATES: &str = "pending, running, completed, failed, cancelled";
    let states = match args.get("states") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                let state = item
                    .as_str()
                    .ok_or_else(|| format!("states must list one of {STATES}, not {item}"))?;
                if STATES.split(", ").any(|known| known == state) {
                    Ok(state.to_string())
                } else {
                    Err(format!(
                        "unknown states entry {state:?}: states are {STATES}"
                    ))
                }
            })
            .collect::<Result<Vec<_>, _>>()?,
        Some(other) => {
            return Err(format!(
                "states must be a list of one of {STATES}, not {other}"
            ));
        }
    };
    Ok(TaskListArgs {
        kind_prefix: string_argument(args, "kind_prefix")?,
        host_id: string_argument(args, "host_id")?,
        session_id: string_argument(args, "session_id")?,
        states,
        daemon_instance_id: daemon_argument(args)?,
    })
}

/// `ReadTaskOutput`'s arguments from its JSON; refuses `tail` with `from_offset`, and a missing `task_id`.
pub fn read_args_of(args: &Value) -> Result<TaskReadArgs, String> {
    let task_id = task_id_argument(args)?;
    let tail = u32_argument(args, "tail")?;
    let from_offset = u64_argument(args, "from_offset")?;
    let limit = u32_argument(args, "limit")?;
    let window = match (tail, from_offset) {
        (Some(_), Some(_)) => {
            return Err(
                "read one window: tail or from_offset, not tail with from_offset".to_string(),
            );
        }
        (Some(tail), None) => TaskReadWindow::Tail(tail),
        (None, Some(offset)) => TaskReadWindow::From {
            offset,
            limit: limit.unwrap_or(DEFAULT_TAIL),
        },
        (None, None) => TaskReadWindow::Tail(DEFAULT_TAIL),
    };
    Ok(TaskReadArgs {
        task_id,
        window,
        daemon_instance_id: daemon_argument(args)?,
    })
}

/// `WaitForTask`'s arguments from its JSON; refuses a `timeout_ms` above [`MAX_WAIT_MS`].
pub fn wait_args_of(args: &Value) -> Result<TaskWaitArgs, String> {
    let task_id = task_id_argument(args)?;
    let timeout_ms = match u64_argument(args, "timeout_ms")? {
        None => MAX_WAIT_MS,
        Some(timeout_ms) if timeout_ms > MAX_WAIT_MS => {
            return Err(format!(
                "timeout_ms waits at most {MAX_WAIT_MS} ms, not {timeout_ms}"
            ));
        }
        Some(timeout_ms) => timeout_ms,
    };
    Ok(TaskWaitArgs {
        task_id,
        timeout_ms,
        tail: u32_argument(args, "tail")?.unwrap_or(DEFAULT_TAIL),
        daemon_instance_id: daemon_argument(args)?,
    })
}

/// `GrepTaskOutput`'s arguments from its JSON; refuses a missing `task_id` or `pattern`, and a
/// `context_lines` above 20 or a `max_matches` above 500.
fn grep_args_of(args: &Value) -> Result<TaskGrepArgs, String> {
    let task_id = task_id_argument(args)?;
    let pattern = match args.get("pattern").and_then(Value::as_str) {
        Some(pattern) if !pattern.is_empty() => pattern.to_string(),
        _ => {
            return Err("pattern is required: the regular expression to search for".to_string());
        }
    };
    let case_insensitive = match args.get("case_insensitive") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(case_insensitive)) => *case_insensitive,
        Some(other) => {
            return Err(format!(
                "case_insensitive must be true or false, not {other}"
            ));
        }
    };
    let context_lines = u32_argument(args, "context_lines")?.unwrap_or(0);
    if context_lines > 20 {
        return Err(format!(
            "context_lines shows at most 20 lines of context, not {context_lines}"
        ));
    }
    let max_matches = u32_argument(args, "max_matches")?.unwrap_or(50);
    if max_matches > 500 {
        return Err(format!(
            "max_matches answers at most 500 matches, not {max_matches}"
        ));
    }
    Ok(TaskGrepArgs {
        task_id,
        pattern,
        case_insensitive,
        context_lines,
        max_matches,
        daemon_instance_id: daemon_argument(args)?,
    })
}

/// `task_id`: the task the call names, as `ListTasks` returned it.
fn task_id_argument(args: &Value) -> Result<String, String> {
    match args.get("task_id").and_then(Value::as_str) {
        Some(task_id) if !task_id.trim().is_empty() => Ok(task_id.to_string()),
        _ => Err("task_id is required: the task_id ListTasks returned".to_string()),
    }
}

/// `daemon_instance_id`: the daemon holding the task, as `StartHost` answered it; absent, `None`.
fn daemon_argument(args: &Value) -> Result<Option<String>, String> {
    string_argument(args, "daemon_instance_id")
}

/// A string argument: `None` when absent, `Some` when a string, a refusal naming `field` when a
/// value of another type.
fn string_argument(args: &Value, field: &str) -> Result<Option<String>, String> {
    match args.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(other) => Err(format!("{field} must be text, not {other}")),
    }
}

/// A whole-number argument: `None` when absent, `Some` when a whole number fitting a `u32`, a
/// refusal naming `field` for anything else.
fn u32_argument(args: &Value, field: &str) -> Result<Option<u32>, String> {
    match args.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .map(Some)
            .ok_or_else(|| format!("{field} must be a whole number, not {value}")),
    }
}

/// A whole-number argument: `None` when absent, `Some` when a whole number, a refusal naming
/// `field` for anything else.
fn u64_argument(args: &Value, field: &str) -> Result<Option<u64>, String> {
    match args.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_u64()
            .map(Some)
            .ok_or_else(|| format!("{field} must be a whole number, not {value}")),
    }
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
