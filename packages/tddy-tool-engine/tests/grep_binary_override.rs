//! Integration tests: which ripgrep `Grep` runs.
//!
//! A jail resolves `rg` through the tool registry (`packages/tddy-actions/tools/rg.yaml`), where
//! `TDDY_RG_BINARY` names another binary. `Grep` outside a jail follows the same variable, so an
//! operator who sets it gets one ripgrep in both places, and a test can be handed a pinned one.
//!
//! They set process-wide state (the environment, the working directory), and rely on each test
//! having a process of its own (`bazel/test_runner`).

use std::path::Path;

use std::sync::Arc;

use tddy_task_api::api::Tasks;
use tddy_task_contract::MemTasks;
use tddy_testing_commons::stub_scripts::write_executable_script;
use tddy_tool_engine::execute_tool;

const RG_BINARY_ENV: &str = "TDDY_RG_BINARY";

/// A ripgrep stand-in at `path` that reports one match, whose text is `answer`, whatever it is asked.
fn a_ripgrep_answering(path: &Path, answer: &str) {
    std::fs::create_dir_all(path.parent().expect("a parent directory"))
        .expect("the tool directory");
    write_executable_script(
        path,
        &format!(
            "#!/bin/sh\nprintf '%s\\n' '{{\"type\":\"match\",\"data\":{{\"lines\":{{\"text\":\"{answer}\"}}}}}}'\n"
        ),
    );
}

/// The host has a ripgrep of its own on `PATH`, in `dir`, that answers `answer`.
fn the_host_path_offers_a_ripgrep_answering(dir: &Path, answer: &str) {
    a_ripgrep_answering(&dir.join("rg"), answer);
    std::env::set_var("PATH", format!("{}:/usr/bin:/bin", dir.display()));
}

/// The text of the one match a `Grep` in an empty worktree reports.
async fn the_match_a_grep_reports() -> String {
    let worktree = tempfile::tempdir().expect("a worktree to search");
    let outcome = execute_tool(
        &tddy_fs_testing::DiskFs,
        worktree.path(),
        "Grep",
        &serde_json::json!({ "pattern": "anything" }).to_string(),
        &MemTasks::new(),
        "grep-binary-test",
    )
    .await;
    assert!(!outcome.is_error, "the grep ran: {}", outcome.error_message);
    let result: serde_json::Value =
        serde_json::from_str(&outcome.result_json).expect("a JSON grep result");
    result["matches"][0]["data"]["lines"]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("one match with its text, got {result}"))
        .to_string()
}

#[tokio::test]
async fn grep_runs_the_ripgrep_the_environment_names() {
    // Given a ripgrep on PATH, and another one the environment names
    let tools = tempfile::tempdir().unwrap();
    the_host_path_offers_a_ripgrep_answering(&tools.path().join("host"), "from PATH");
    let named = tools.path().join("named/ripgrep");
    a_ripgrep_answering(&named, "from the environment");
    std::env::set_var(RG_BINARY_ENV, &named);

    // When / Then
    assert_eq!(the_match_a_grep_reports().await, "from the environment");
}

#[tokio::test]
async fn a_relative_path_in_the_environment_starts_at_the_host_process_not_at_the_worktree() {
    // Given a ripgrep named relative to the directory this process runs in
    let tools = tempfile::tempdir().unwrap();
    the_host_path_offers_a_ripgrep_answering(&tools.path().join("host"), "from PATH");
    a_ripgrep_answering(&tools.path().join("named/ripgrep"), "from the environment");
    std::env::set_current_dir(tools.path()).unwrap();
    std::env::set_var(RG_BINARY_ENV, "named/ripgrep");

    // When / Then
    assert_eq!(the_match_a_grep_reports().await, "from the environment");
}

#[tokio::test]
async fn grep_runs_the_ripgrep_on_path_when_the_environment_names_none() {
    // Given a ripgrep on PATH, and the variable set to nothing
    let tools = tempfile::tempdir().unwrap();
    the_host_path_offers_a_ripgrep_answering(&tools.path().join("host"), "from PATH");
    std::env::set_var(RG_BINARY_ENV, "");

    // When / Then
    assert_eq!(the_match_a_grep_reports().await, "from PATH");
}
