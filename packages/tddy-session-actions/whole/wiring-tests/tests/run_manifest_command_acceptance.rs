//! Acceptance test for running a declared session action, on the real action runtime.

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;
use tddy_session_actions::session_actions::{
    parse_action_manifest_yaml, run_manifest_command, ActionManifest,
};

fn unique_temp_session_dir(label: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "session_actions_acceptance_{label}_{}_{}",
        std::process::id(),
        nanos
    ))
}

/// The invocation executor must run the declared command and return a structured JSON record
/// (stdout/stderr/exit_code).
#[test]
fn run_manifest_command_must_return_ok_with_invocation_record() {
    // Running a command spawns it on the injected task source and action runtime; the program's
    // wiring injects the real ones, this test the port's fake and the real runtime.
    tddy_session_actions::session_actions::runtime::set_tasks_factory(std::sync::Arc::new(
        tddy_task_contract::MemTasks::new(),
    ));
    tddy_session_actions::session_actions::runtime::set_action_runtime(std::sync::Arc::new(
        tddy_actions::ProcessRuntime,
    ));
    // Given
    let session = unique_temp_session_dir("invoke");
    fs::create_dir_all(&session).expect("mkdir session");
    let manifest: ActionManifest = parse_action_manifest_yaml(
        r#"
version: 1
id: noop
summary: N
architecture: native
command: ["true"]
"#,
    )
    .expect("fixture manifest");

    // When
    let out = run_manifest_command(session.as_path(), None, &manifest, &json!({}));

    // Then
    assert!(
        out.is_ok(),
        "running the command must return a JSON invocation record; got {out:?}"
    );
}
