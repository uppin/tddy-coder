//! The task registry's retention policy, driven through the real executor: every `execute_tool`
//! invocation registers a task, and the registry's 200-task cap evicts the oldest terminal ones.
//! Moved out of `tddy-tool-engine`'s own tests, which run on the `Tasks` port's in-memory fake —
//! the cap and its eviction live behind the port, so this test needs the real registry.

use tddy_task::TaskStatus;
use tddy_tool_engine::execute_tool;
use tempfile::tempdir;

/// Wait until the task handle reaches any terminal status.
async fn wait_terminal(handle: &std::sync::Arc<tddy_task::TaskHandle>) {
    let mut rx = handle.status_watch();
    loop {
        if rx.borrow().is_terminal() {
            return;
        }
        if rx.changed().await.is_err() {
            return;
        }
    }
}

#[tokio::test]
async fn many_sync_invocations_keep_registry_at_or_below_cap() {
    // Given — a fresh registry with a file to read
    let dir = tempdir().unwrap();
    std::fs::write(dir.path().join("f.txt"), "x").unwrap();
    let registry = tddy_task::TaskRegistry::new();

    // When — 210 fast Read invocations exceed the 200-task cap
    invoke_read_n_times(dir.path(), &registry, 210).await;

    // Then — cap eviction keeps the list at or below 200
    let count = registry.list().await.len();
    assert!(
        count <= 200,
        "registry must stay at or below the 200-task cap after eviction; got {count}"
    );
}

/// Invoke Read on `f.txt` inside `dir` exactly `n` times, waiting for each task to reach
/// terminal status before proceeding so the exit-monitor has a chance to evict stale entries.
async fn invoke_read_n_times(dir: &std::path::Path, registry: &tddy_task::TaskRegistry, n: usize) {
    for _ in 0..n {
        let outcome = execute_tool(
            &tddy_fs_testing::DiskFs,
            dir,
            "Read",
            &serde_json::json!({ "path": "f.txt" }).to_string(),
            registry,
            "test-session",
        )
        .await;
        // Drain each task to terminal so the exit-monitor's evict_over_cap fires.
        if let Some(handle) = registry.get_by_str(&outcome.job_id).await {
            wait_terminal(&handle).await;
            // Yield to give exit_monitor's tokio::spawn a chance to call evict_over_cap.
            tokio::task::yield_now().await;
        }
    }
}
