//! CLI subcommands: `submit`, `ask`, `transition`, `get-schema`, `list-schemas`,
//! `set-session-context`, `persist-changeset-workflow`.
//!
//! Workflow goal names and schema filenames are defined in `packages/tddy-workflow-recipes/goals.json`
//! (the `tddy_workflow_recipes` crate). The schemas reach these commands through the
//! [`GoalSchemas`] port, which the binary that wires this library implements.

mod changeset_commands;
mod relay;
mod session_tools;
mod spawn_conversation;

use anyhow::{Context, Result};
use clap::Parser;
use std::io::{self, Read};
use std::path::PathBuf;

use crate::session_actions_cli;
use relay::{relay_ask, relay_invoke_action, relay_list_actions, relay_submit, relay_transition};
use tddy_core::toolcall::{
    dispatch_toolcall, AskQuestionItem, AskRequest, AskResponse, InvokeActionRelayRequest,
    InvokeActionRelayResponse, ListActionsRelayRequest, ListActionsRelayResponse, SubmitRequest,
    SubmitResponse, TransitionRequest,
};
use tddy_workflow_recipes_api::api::goal_schemas::{GoalSchemas, SchemaError};

/// Maximum bytes read from stdin or accepted inline `--data` for `submit` / `ask` (DoS guard).
const MAX_CLI_INPUT_BYTES: usize = 16 * 1024 * 1024;

/// Submit structured output. Validates against schema, relays to tddy-coder via TDDY_SOCKET.
#[derive(Parser)]
#[command(name = "submit")]
pub struct SubmitArgs {
    /// Goal name for validation (uses embedded schema). Required for validation.
    #[arg(long)]
    pub goal: Option<String>,

    /// JSON data (alternative to stdin).
    #[arg(long)]
    pub data: Option<String>,

    /// Read JSON from stdin. Use with pipe or heredoc to avoid shell escaping issues.
    #[arg(long)]
    pub data_stdin: bool,
}

/// Ask clarification questions. Blocks until user answers in TUI.
#[derive(Parser)]
#[command(name = "ask")]
pub struct AskArgs {
    /// Questions JSON (alternative to stdin). Format: {"questions":[{"header":"...","question":"...","options":[...],"multiSelect":false}]}
    #[arg(long)]
    pub data: Option<String>,
}

pub use crate::cli::spawn_conversation::{
    SpawnConversationArgs, SpawnConversationCancelArgs, SpawnConversationStatusArgs,
};

/// Print every tool available to the session as a JSON array (name, description,
/// input_schema_json) — the workflow MCP tools + exec catalog + subagent tools + the Bash CLI
/// subcommands. Consumed by the web Inspector → Tools panel (via the coder's `ListExecTools`).
#[derive(Parser)]
#[command(name = "list-tools")]
pub struct ListToolsArgs {}

/// Transition the workflow state machine to another goal (agent-driven orchestration).
///
/// The orchestrator agent calls this (without `--provisional`) to commit a transition and receive
/// the next goal's instructions. Subagents call it **with** `--provisional`: the transition is
/// recorded but not committed until the orchestrator verifies their work and commits.
#[derive(Parser)]
#[command(name = "transition")]
pub struct TransitionArgs {
    /// Target goal id to transition into (e.g. `plan`, `red`, `green`).
    #[arg(long)]
    pub to: String,

    /// Mark this transition provisional (subagents pass this). Provisional transitions are recorded
    /// but not committed until the orchestrator commits.
    #[arg(long, default_value_t = false)]
    pub provisional: bool,
}

/// List registered workflow goals / JSON Schemas (machine-readable JSON).
#[derive(Parser)]
#[command(name = "list-schemas")]
pub struct ListSchemasArgs {}

/// Merge JSON key/value pairs into the active workflow session context.
#[derive(Parser)]
#[command(name = "set-session-context")]
pub struct SetSessionContextArgs {
    /// JSON object to merge into session context (same size limits as submit).
    #[arg(long)]
    pub data: Option<String>,
}

/// Merge validated workflow/demo JSON into `changeset.yaml` (`workflow` block).
#[derive(Parser)]
#[command(name = "persist-changeset-workflow")]
pub struct PersistChangesetWorkflowArgs {
    /// Directory containing `changeset.yaml` (session / plan dir).
    #[arg(long)]
    pub session_dir: PathBuf,

    /// JSON body for the `workflow` block (validated against `changeset-workflow` schema).
    #[arg(long)]
    pub data: Option<String>,
}

/// List session action manifests (JSON printed to stdout).
///
/// When `TDDY_SOCKET` is set the request is relayed to the session-owning process (which may be a
/// remote host); `--session-dir` is then ignored. Without `TDDY_SOCKET` the local `--session-dir`
/// is used for backward-compatible direct discovery.
#[derive(Parser)]
#[command(name = "list-actions")]
pub struct ListActionsArgs {
    /// Directory containing session artifacts (`actions/` subtree). Used only in local
    /// (non-relay) mode when `TDDY_SOCKET` is not set.
    #[arg(long)]
    pub session_dir: Option<PathBuf>,

    /// Filter by relative-path prefix (e.g. `packages/foo`).
    #[arg(long)]
    pub path: Option<String>,

    /// Case-insensitive substring filter on action id, summary, or path.
    #[arg(long)]
    pub query: Option<String>,

    /// Maximum actions to return.
    #[arg(long)]
    pub limit: Option<usize>,

    /// Zero-based offset into the result set (for pagination).
    #[arg(long, default_value_t = 0)]
    pub offset: usize,
}

/// Invoke one session action with validated JSON (`--data`).
///
/// When `TDDY_SOCKET` is set the request is relayed to the session-owning process; `--session-dir`
/// is then ignored. Without `TDDY_SOCKET`, `--session-dir` is required.
#[derive(Parser)]
#[command(name = "invoke-action")]
pub struct InvokeActionArgs {
    /// Directory containing session artifacts. Used only in local (non-relay) mode.
    #[arg(long)]
    pub session_dir: Option<PathBuf>,

    /// Relative path identifier of the action (e.g. `packages/foo/build` or `run-tests`).
    #[arg(long)]
    pub action: String,

    /// JSON object passed to the manifest input schema mapper.
    #[arg(long)]
    pub data: String,
}

/// Get JSON schema for a goal.
#[derive(Parser)]
#[command(name = "get-schema")]
pub struct GetSchemaArgs {
    /// Goal name (plan, red, green, acceptance-tests, evaluate-changes, validate, refactor, update-docs, demo).
    pub goal: String,

    /// Write schema to file (creates common/ subdirs as needed).
    #[arg(short, long)]
    pub output: Option<PathBuf>,
}

/// Exit codes: 0=success, 1=general failure, 2=usage error, 3=validation error
pub async fn run_submit(
    fs: &dyn tddy_fs_contract::Fs,
    schemas: &dyn GoalSchemas,
    args: SubmitArgs,
) -> Result<()> {
    let json_str = read_input(&args.data, args.data_stdin)?;

    let data: serde_json::Value = serde_json::from_str(&json_str).map_err(|e| {
        output_error(&format!("invalid JSON: {}", e), 1);
        e
    })?;

    let goal = resolve_submit_goal(
        args.goal.as_deref(),
        data.get("goal").and_then(|v| v.as_str()),
    );

    if schemas.schema(&goal).is_some() {
        if let Err(errors) = schemas.validate_output(&goal, &json_str) {
            let tip = schemas.validation_error_tip(&goal);
            output_validation_error_with_tip(&errors, &tip);
            std::process::exit(3);
        }
    }

    if let Some(socket_path) = std::env::var_os("TDDY_SOCKET") {
        relay_submit(std::path::Path::new(&socket_path), &goal, &data).await?;
    } else {
        // Nothing to report to: a validated submission that reached no session is not a success.
        //
        // TODO(headless-driver): this branch used to persist a `branch-review` submission's
        // `review.md` into `TDDY_SESSION_DIR` and report success with no socket — deleted with the
        // local no-session success path; see
        // `docs/dev/changesets/2026-11-05-agent-tools-headless-driver.md`.
        output_error(&no_session_message(fs), 1);
    }

    Ok(())
}

/// Resolve the goal a submission is routed on: `--goal` when given, otherwise the payload's own
/// `goal` field. Both are authoritative, so a disagreement is a usage error rather than a silent
/// pick, and a submission that names no goal anywhere has no task to deliver to — the workflow
/// goals without a registered schema (`assess`, `orchestrate`, `grill`, …) carry no `goal` field,
/// so `--goal` is their only routing signal.
///
/// Exits the process (code 2) rather than returning on either error, matching `run_get_schema`.
fn resolve_submit_goal(goal_flag: Option<&str>, payload_goal: Option<&str>) -> String {
    match (goal_flag, payload_goal) {
        (Some(flag), Some(payload)) if flag != payload => {
            output_error(
                &format!(
                    "goal mismatch: --goal {flag} but the payload's \"goal\" field is {payload}. \
                     A submission belongs to one task — resubmit under the goal you are answering."
                ),
                2,
            );
            unreachable!("output_error exits")
        }
        (Some(goal), _) | (None, Some(goal)) => goal.to_string(),
        (None, None) => {
            output_error(
                "no goal to submit to: pass --goal <goal>, or carry a \"goal\" field in the \
                 payload. Run `tddy-tools list-schemas` to see the registered goals.",
                2,
            );
            unreachable!("output_error exits")
        }
    }
}

fn read_input(data_arg: &Option<String>, data_stdin: bool) -> Result<String> {
    let buf = if data_stdin {
        let mut buf = String::new();
        io::stdin().read_to_string(&mut buf)?;
        buf
    } else if let Some(ref s) = data_arg {
        s.clone()
    } else {
        let mut buf = String::new();
        io::stdin().read_to_string(&mut buf)?;
        buf
    };
    if buf.len() > MAX_CLI_INPUT_BYTES {
        anyhow::bail!(
            "input exceeds {} bytes (CLI limit for submit/ask)",
            MAX_CLI_INPUT_BYTES
        );
    }
    Ok(buf)
}

fn output_success(goal: &str) {
    let out = serde_json::json!({
        "status": "ok",
        "goal": goal
    });
    println!("{}", serde_json::to_string(&out).unwrap());
}

/// What a command that needs a session says when none is named: all three places one can be.
pub(crate) fn no_session_message(fs: &dyn tddy_fs_contract::Fs) -> String {
    crate::session_source::resolve_current_session(fs, None)
        .err()
        .map_or_else(
            || "no session to report to".to_string(),
            |missing| missing.to_string(),
        )
}

fn output_error(msg: &str, code: i32) {
    let out = serde_json::json!({
        "status": "error",
        "message": msg
    });
    eprintln!("{}", msg);
    println!("{}", serde_json::to_string(&out).unwrap());
    std::process::exit(code);
}

fn output_validation_error(errors: &[String]) {
    let out = serde_json::json!({
        "status": "error",
        "errors": errors
    });
    println!("{}", serde_json::to_string(&out).unwrap());
    std::process::exit(3);
}

fn output_validation_error_with_tip(errors: &[SchemaError], tip: &str) {
    let error_strings: Vec<String> = errors
        .iter()
        .map(|e| {
            if e.instance_path.is_empty() {
                e.message.clone()
            } else {
                format!("{}: {}", e.instance_path, e.message)
            }
        })
        .collect();
    let out = serde_json::json!({
        "status": "error",
        "errors": error_strings,
        "tip": tip
    });
    eprintln!("{}", tip);
    println!("{}", serde_json::to_string(&out).unwrap());
    std::process::exit(3);
}

pub async fn run_ask(fs: &dyn tddy_fs_contract::Fs, args: AskArgs) -> Result<()> {
    let json_str = read_input(&args.data, false)?;

    let parsed: serde_json::Value = serde_json::from_str(&json_str).map_err(|e| {
        output_error(&format!("invalid JSON: {}", e), 1);
        e
    })?;

    let questions = parsed
        .get("questions")
        .and_then(|v| v.as_array())
        .ok_or_else(|| {
            output_error("missing or invalid 'questions' array", 2);
            anyhow::anyhow!("invalid questions format")
        })?;

    let questions: Vec<AskQuestionItem> =
        serde_json::from_value(serde_json::Value::Array(questions.clone())).map_err(|e| {
            output_error(&format!("invalid questions format: {}", e), 2);
            e
        })?;

    if let Some(socket_path) = std::env::var_os("TDDY_SOCKET") {
        relay_ask(std::path::Path::new(&socket_path), &questions).await?;
    } else {
        output_error(&no_session_message(fs), 1);
    }

    Ok(())
}

pub use crate::cli::spawn_conversation::{
    run_spawn_conversation, run_spawn_conversation_cancel, run_spawn_conversation_status,
};

pub use crate::cli::session_tools::{run_call_tool, run_list_tools, CallToolArgs};

pub async fn run_transition(fs: &dyn tddy_fs_contract::Fs, args: TransitionArgs) -> Result<()> {
    if let Some(socket_path) = std::env::var_os("TDDY_SOCKET") {
        relay_transition(
            std::path::Path::new(&socket_path),
            &args.to,
            args.provisional,
        )
        .await?;
    } else {
        output_error(&no_session_message(fs), 1);
    }
    Ok(())
}

pub use crate::cli::changeset_commands::{
    run_list_schemas, run_persist_changeset_workflow, run_set_session_context,
};

pub async fn run_list_actions(fs: &dyn tddy_fs_contract::Fs, args: ListActionsArgs) -> Result<()> {
    if let Some(socket_path) = std::env::var_os("TDDY_SOCKET") {
        relay_list_actions(fs, std::path::Path::new(&socket_path), &args).await?;
    } else {
        let session_dir = args.session_dir.as_deref().ok_or_else(|| {
            anyhow::anyhow!("--session-dir is required when TDDY_SOCKET is not set")
        })?;
        session_actions_cli::run_list_actions(
            fs,
            session_dir,
            args.path.as_deref(),
            args.query.as_deref(),
            args.limit,
            args.offset,
        )?;
    }
    Ok(())
}

pub async fn run_invoke_action(
    fs: &dyn tddy_fs_contract::Fs,
    args: InvokeActionArgs,
) -> Result<()> {
    if let Some(socket_path) = std::env::var_os("TDDY_SOCKET") {
        relay_invoke_action(fs, std::path::Path::new(&socket_path), &args).await?;
    } else {
        let session_dir = args.session_dir.as_deref().ok_or_else(|| {
            anyhow::anyhow!("--session-dir is required when TDDY_SOCKET is not set")
        })?;
        session_actions_cli::run_invoke_action(fs, session_dir, &args.action, &args.data)?;
    }
    Ok(())
}

pub fn run_get_schema(
    fs: &dyn tddy_fs_contract::Fs,
    schemas: &dyn GoalSchemas,
    args: GetSchemaArgs,
) -> Result<()> {
    let content = match schemas.schema(&args.goal) {
        Some(c) => c,
        None => {
            output_error(&format!("unknown goal: {}", args.goal), 2);
            unreachable!("output_error exits")
        }
    };
    if let Some(ref out_path) = args.output {
        if let Err(e) = schemas.write_schema_to_path(fs, &args.goal, out_path) {
            output_error(&format!("failed to write schema: {}", e), 1);
        }
    } else {
        println!("{}", content);
    }
    Ok(())
}

#[cfg(test)]
mod list_tools_tests {
    use crate::cli::session_tools::all_session_tools;

    #[test]
    fn list_tools_includes_mcp_exec_and_cli_tools() {
        let names: Vec<String> =
            all_session_tools(&tddy_fs_testing::disk_fs(), Default::default())
                .into_iter()
            .map(|t| t.name)
            .collect();
        for expected in ["spawn_conversation", "Read", "Shell", "submit"] {
            assert!(
                names.iter().any(|n| n == expected),
                "list-tools must advertise {expected}; got {names:?}"
            );
        }
    }
}
