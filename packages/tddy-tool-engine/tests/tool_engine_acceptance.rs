//! Acceptance tests: every execute_tool invocation registers a task on the `Tasks` port.
//!
//! Verifies the "every action is a task" invariant established in the background-tasks changeset.
//! Tests are driven directly through `execute_tool` — no RPC transport, no daemon process — and
//! run on the port's in-memory fake. The one test that needs the real registry's retention
//! policy lives in the crate's wiring tests (`whole/wiring-tests`).

use tddy_session_lifecycle::tool_engine::execute_tool;
use tddy_task_api::api::{TaskStatus, Tasks};
use tddy_task_contract::MemTasks;
use tempfile::tempdir;

// ─── Helpers ─────────────────────────────────────────────────────────────────

/// Call execute_tool(Read) on `filename` inside a fresh tempdir.
async fn read_file_in_registry(
    registry: &MemTasks,
    filename: &str,
    content: &str,
) -> tddy_session_lifecycle::tool_engine::ToolOutcome {
    let dir = tempdir().unwrap();
    std::fs::write(dir.path().join(filename), content).unwrap();
    execute_tool(
        &tddy_fs_testing::DiskFs,
        dir.path(),
        "Read",
        &serde_json::json!({ "path": filename }).to_string(),
        registry,
        "test-session",
    )
    .await
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[tokio::test]
async fn sync_tool_invocation_registers_a_completed_task() {
    // Given — a fresh registry and a readable file
    let registry = MemTasks::new();

    // When — Read tool is executed
    let outcome = read_file_in_registry(&registry, "hello.txt", "hello world").await;

    // Then — outcome succeeds and carries a job_id
    assert!(!outcome.is_error, "Read must succeed");
    assert!(!outcome.job_id.is_empty(), "outcome.job_id must be set");

    // And the registry has exactly one task matching that id
    let tasks = registry.list().await;
    assert_eq!(tasks.len(), 1, "Read must register exactly one task");
    let task = &tasks[0];
    assert_eq!(task.id.0, outcome.job_id);
    assert_eq!(task.kind, "execute_tool:Read");
    assert!(
        matches!(task.status(), TaskStatus::Completed { .. }),
        "sync task must be terminal immediately"
    );
}

#[tokio::test]
async fn failed_sync_tool_registers_a_failed_task() {
    // Given — a fresh registry with a worktree containing no matching file
    let dir = tempdir().unwrap();
    let registry = MemTasks::new();

    // When — Read on a nonexistent file
    let outcome = execute_tool(
        &tddy_fs_testing::DiskFs,
        dir.path(),
        "Read",
        &serde_json::json!({ "path": "missing.txt" }).to_string(),
        &registry,
        "test-session",
    )
    .await;

    // Then — outcome is an error and a task is still registered
    assert!(
        outcome.is_error,
        "Read on missing file must return an error"
    );
    assert!(
        !outcome.job_id.is_empty(),
        "even error outcomes must have a job_id"
    );

    let tasks = registry.list().await;
    assert_eq!(tasks.len(), 1, "error Read must still register a task");
    let task = &tasks[0];
    assert!(
        matches!(task.status(), TaskStatus::Failed { .. }),
        "error outcome must register a Failed task, got {:?}",
        task.status()
    );
}

#[tokio::test]
async fn shell_background_job_registers_a_task_with_output_channel() {
    // Given — a fresh registry and a temp worktree
    let dir = tempdir().unwrap();
    let registry = MemTasks::new();

    // When — Shell with block_until_ms=0 (background detach)
    let outcome = execute_tool(
        &tddy_fs_testing::DiskFs,
        dir.path(),
        "Shell",
        &serde_json::json!({ "command": "echo hello", "block_until_ms": 0 }).to_string(),
        &registry,
        "test-session",
    )
    .await;

    // Then — outcome carries job_running=true and a non-empty job_id
    assert!(
        outcome.job_running,
        "background Shell must return job_running=true"
    );
    assert!(
        !outcome.job_id.is_empty(),
        "background Shell must return a non-empty job_id"
    );

    // And the task is registered with a combined output channel
    let tasks = registry.list().await;
    assert_eq!(
        tasks.len(),
        1,
        "background Shell must register exactly one task"
    );
    let task = &tasks[0];
    assert_eq!(task.id.0, outcome.job_id);
    assert_eq!(task.kind, "execute_tool:Shell");
    assert_eq!(
        task.channels().len(),
        1,
        "background Shell task must have one output channel"
    );
}

#[tokio::test]
async fn await_tool_returns_when_background_shell_completes() {
    // Given — a background shell job
    let dir = tempdir().unwrap();
    let registry = MemTasks::new();
    let spawn = execute_tool(
        &tddy_fs_testing::DiskFs,
        dir.path(),
        "Shell",
        &serde_json::json!({ "command": "echo done", "block_until_ms": 0 }).to_string(),
        &registry,
        "test-session",
    )
    .await;
    let job_id = spawn.job_id.clone();

    // When — Await is called with the job_id and a generous timeout
    let result = execute_tool(
        &tddy_fs_testing::DiskFs,
        dir.path(),
        "Await",
        &serde_json::json!({ "job_id": &job_id, "timeout_ms": 5000 }).to_string(),
        &registry,
        "test-session",
    )
    .await;

    // Then — Await completes without timing out
    assert!(
        !result.is_error,
        "Await must not return an error; got {:?}",
        result.error_message
    );
    let v: serde_json::Value =
        serde_json::from_str(&result.result_json).expect("Await result must be valid JSON");
    assert_eq!(
        v.get("completed").and_then(|t| t.as_bool()),
        Some(true),
        "Await must report completed=true when the job finishes before the timeout"
    );
}
