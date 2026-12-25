//! Integration tests for FlowRunner-based plan execution.
//!
//! Verifies plan goal produces plan output via WorkflowEngine (graph-flow path).
//!
//! Uses tddy-coder --agent stub (StubBackend) with SKIP_QUESTIONS so the test does not need clarification input.
//! Runs as subprocess with piped stdin ("a\n" for plan approval) to avoid blocking.

mod common;

use std::path::PathBuf;

fn temp_output_dir() -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("tddy-flowrunner-plan-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create output dir");
    dir
}

/// Plan goal produces a plan directory when given feature input.
/// Uses tddy-coder --agent stub (StubBackend) with piped stdin for plan approval.
/// TDDY_SESSIONS_DIR set to temp dir so tests do not write to production ~/.tddy.
#[test]
#[cfg(unix)]
fn run_plan_via_flow_runner_produces_session_directory() {
    // Given
    let sessions_base = temp_output_dir();
    let sessions_base_str = sessions_base.to_str().expect("path");

    let mut cmd = assert_cmd::Command::new(tddy_workspace_bins::absolute_program(env!(
        "CARGO_BIN_EXE_tddy-coder"
    )));
    cmd.args([
        "--tddy-data-dir",
        sessions_base_str,
        "--agent",
        "stub",
        "--recipe",
        "tdd",
        "--goal",
        "plan",
        "--prompt",
        "Add user authentication SKIP_QUESTIONS",
    ])
    .write_stdin("a\n");

    // When
    cmd.assert().success();

    // Then
    let sessions_dir = sessions_base.join(tddy_core::output::SESSIONS_SUBDIR);
    let session_dir = std::fs::read_dir(&sessions_dir)
        .expect("sessions dir should exist")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| p.is_dir())
        .expect("at least one session dir should exist");
    assert!(
        session_dir.is_dir(),
        "session_dir should be a directory: {}",
        session_dir.display()
    );
    let prd_path = session_dir.join("artifacts").join("PRD.md");
    assert!(
        prd_path.exists(),
        "artifacts/PRD.md should exist in session_dir {}; contents: {:?}",
        session_dir.display(),
        std::fs::read_dir(&session_dir).ok().map(|d| d
            .filter_map(|e| e.ok())
            .map(|e| e.file_name())
            .collect::<Vec<_>>())
    );
    // TODO content is merged into PRD.md as last section; no separate TODO.md
    let prd_content = std::fs::read_to_string(&prd_path).expect("read PRD.md");
    assert!(
        prd_content.contains("- [ ]") || prd_content.contains("## TODO"),
        "PRD.md should contain TODO content (as last section); got: {}",
        &prd_content[..prd_content.floor_char_boundary(500)]
    );

    let _ = std::fs::remove_dir_all(&sessions_base);
}
