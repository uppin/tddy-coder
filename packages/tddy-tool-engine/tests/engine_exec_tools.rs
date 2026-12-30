//! The engine run through the `ExecTools` port: a caller that names only the api reaches the same
//! tools, with the environment it passed.

use tddy_task_contract::MemTasks;
use tddy_tool_engine::EngineExecTools;
use tddy_tool_engine_api::api::exec_tools::{ExecToolCall, ExecTools};
use tddy_tool_engine_api::api::outcome::ToolOutcome;

/// `tool_name` run through the port in `worktree_root`, with `extra_env` for its commands.
async fn run_through_the_port(
    worktree_root: &std::path::Path,
    tool_name: &str,
    args: serde_json::Value,
    extra_env: &[(String, String)],
) -> ToolOutcome {
    let tools: &dyn ExecTools = &EngineExecTools;
    tools
        .execute(ExecToolCall {
            fs: &tddy_fs_testing::DiskFs,
            worktree_root,
            tool_name,
            args_json: &args.to_string(),
            tasks: &MemTasks::new(),
            session_id: "port-session",
            extra_env,
        })
        .await
}

#[tokio::test]
async fn a_read_through_the_port_answers_the_files_content() {
    // Given
    let worktree = tempfile::tempdir().unwrap();
    std::fs::write(worktree.path().join("greeting.txt"), "hello port").unwrap();

    // When
    let outcome = run_through_the_port(
        worktree.path(),
        "Read",
        serde_json::json!({ "path": "greeting.txt" }),
        &[],
    )
    .await;

    // Then
    assert!(!outcome.is_error, "{}", outcome.error_message);
    assert!(
        outcome.result_json.contains("hello port"),
        "{}",
        outcome.result_json
    );
}

#[tokio::test]
async fn a_shell_command_run_through_the_port_sees_the_extra_environment() {
    // Given
    let worktree = tempfile::tempdir().unwrap();

    // When
    let outcome = run_through_the_port(
        worktree.path(),
        "Shell",
        serde_json::json!({ "command": "env" }),
        &[("PASSED_THROUGH".to_string(), "kept".to_string())],
    )
    .await;

    // Then
    assert!(
        outcome.result_json.contains("PASSED_THROUGH=kept"),
        "{} / {}",
        outcome.result_json,
        outcome.error_message
    );
}
