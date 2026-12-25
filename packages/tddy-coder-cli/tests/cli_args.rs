//! Acceptance tests for CLI argument parsing changes from TDD Workflow Restructure PRD.
//!
//! AC4: --goal evaluate is accepted (replaces --goal validate-changes)
//! AC12: --goal demo works standalone with --session-dir

mod common;

use assert_cmd::Command;
use std::fs;
use std::path::Path;

fn tddy_coder_bin() -> Command {
    assert_cmd::Command::new(tddy_workspace_bins::absolute_program(env!(
        "CARGO_BIN_EXE_tddy-coder"
    )))
}

/// Fake claude script that exits immediately with minimal NDJSON.
/// Prevents tests from blocking on real agent invocation.
#[cfg(unix)]
fn create_fake_claude_quick_exit(dir: &Path) -> std::io::Result<()> {
    let script = r#"#!/bin/sh
printf '%s\n' '{"type":"system","subtype":"init","session_id":"fake-sess"}'
printf '%s\n' '{"type":"result","subtype":"success","result":"","session_id":"fake-sess","is_error":false}'
exit 0
"#;
    let script_path = dir.join("claude");
    fs::write(&script_path, script)?;
    use std::os::unix::fs::PermissionsExt;
    let mut perms = fs::metadata(&script_path)?.permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&script_path, perms)?;
    Ok(())
}

/// Fake tddy-tools that satisfies verify_tddy_tools_available's `--help` check.
#[cfg(unix)]
fn create_fake_tddy_tools(dir: &Path) -> std::io::Result<()> {
    let script = "#!/bin/sh\necho 'tddy-tools stub'\nexit 0\n";
    let script_path = dir.join("tddy-tools");
    fs::write(&script_path, script)?;
    use std::os::unix::fs::PermissionsExt;
    let mut perms = fs::metadata(&script_path)?.permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&script_path, perms)?;
    Ok(())
}

/// `--recipe tdd|bugfix|free-prompting|grill-me|review` is accepted; invalid values are rejected.
#[test]
fn cli_accepts_recipe_flag() {
    // When
    let output = tddy_coder_bin()
        .arg("--help")
        .output()
        .expect("run tddy-coder --help");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("--recipe"),
        "--recipe should appear in help output, stdout: {}",
        stdout
    );
    let recipe_help = stdout
        .split("--recipe <RECIPE>")
        .nth(1)
        .expect("--recipe must appear in --help");
    assert!(
        recipe_help.contains("tdd"),
        "help --recipe must list 'tdd'; got:{}",
        recipe_help
    );
    assert!(
        recipe_help.contains("bugfix"),
        "help --recipe must list 'bugfix'; got:{}",
        recipe_help
    );
    assert!(
        recipe_help.contains("free-prompting"),
        "help --recipe must list 'free-prompting'; got:{}",
        recipe_help
    );
    assert!(
        recipe_help.contains("grill-me"),
        "help --recipe must list 'grill-me'; got:{}",
        recipe_help
    );
    assert!(
        recipe_help.contains("review"),
        "help --recipe must list 'review'; got:{}",
        recipe_help
    );

    let mut cmd_bad = tddy_coder_bin();
    cmd_bad.args(["--recipe", "unknown-recipe"]);
    let out_bad = cmd_bad
        .output()
        .expect("run tddy-coder --recipe unknown-recipe");
    let stderr_bad = String::from_utf8_lossy(&out_bad.stderr);
    assert!(
        stderr_bad.contains("invalid value") || stderr_bad.contains("isn't a valid value"),
        "invalid --recipe should be rejected, stderr: {}",
        stderr_bad
    );
}

/// Help and `--recipe` validation include **`review`** with other shipped recipes.
#[test]
fn cli_accepts_recipe_review() {
    // When
    let mut cmd = tddy_coder_bin();
    cmd.arg("--help");
    let output = cmd.output().expect("run tddy-coder --help");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let recipe_help = stdout
        .split("--recipe <RECIPE>")
        .nth(1)
        .expect("--recipe must appear in --help");
    // Then
    assert!(
        recipe_help.contains("review"),
        "--help --recipe section must list review; got:{}",
        recipe_help
    );

    let mut cmd_ok = tddy_coder_bin();
    cmd_ok.args(["--recipe", "review", "--goal", "plan"]);
    let out_ok = cmd_ok.output().expect("run tddy-coder --recipe review");
    let stderr_ok = String::from_utf8_lossy(&out_ok.stderr);
    assert!(
        !stderr_ok.contains("invalid value 'review'")
            && !stderr_ok.contains("'review' isn't a valid value"),
        "--recipe review must be accepted by clap; stderr: {}",
        stderr_ok
    );
}

/// Codex agent is accepted on the CLI (`--agent codex`) once wired in clap + `build_spec_backend`.
#[test]
fn cli_accepts_agent_codex() {
    // When
    let mut cmd = tddy_coder_bin();
    cmd.args(["--agent", "codex", "--goal", "plan"]);
    let output = cmd.output().expect("run tddy-coder");
    let stderr = String::from_utf8_lossy(&output.stderr);

    // Then

    assert!(
        !stderr.contains("invalid value 'codex'")
            && !stderr.contains("'codex' isn't a valid value"),
        "--agent codex should be accepted by the CLI parser, stderr: {}",
        stderr
    );
}

/// Acceptance: --mouse flag is accepted by CLI for enabling mouse/touch mode in TUI.
#[test]
fn cli_accepts_mouse_flag() {
    // When
    let mut cmd = tddy_coder_bin();
    cmd.arg("--help");
    let output = cmd.output().expect("run tddy-coder --help");
    let stdout = String::from_utf8_lossy(&output.stdout);

    // Then
    assert!(
        stdout.contains("--mouse") || stdout.contains("mouse"),
        "--mouse flag should appear in help output, stdout: {}",
        stdout
    );
}

/// AC4: CLI argument parsing accepts `--goal evaluate`.
#[test]
fn cli_accepts_evaluate_goal() {
    // When
    let mut cmd = tddy_coder_bin();
    cmd.args(["--goal", "evaluate"]);
    let output = cmd.output().expect("run tddy-coder");
    let stderr = String::from_utf8_lossy(&output.stderr);

    // Then

    // The command may fail for other reasons (e.g. missing --session-dir),
    // but it should NOT fail because "evaluate" is an invalid goal value.
    assert!(
        !stderr.contains("invalid value 'evaluate'")
            && !stderr.contains("'evaluate' isn't a valid value"),
        "--goal evaluate should be accepted by the CLI parser, stderr: {}",
        stderr
    );
}

/// AC12: `--goal demo --session-dir <path>` is accepted by the CLI.
/// The CLI should recognize "demo" as a valid goal value.
///
/// This test will fail until:
/// - "demo" is added to the value_parser in CLI Args struct
#[test]
#[cfg(unix)]
fn standalone_demo_goal() {
    // Given
    let tmp = std::env::temp_dir().join(format!("tddy-cli-demo-standalone-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).expect("create tmp");
    create_fake_claude_quick_exit(&tmp).expect("create fake claude");
    create_fake_tddy_tools(&tmp).expect("create fake tddy-tools");

    let session_dir = tmp.join("plan");
    std::fs::create_dir_all(&session_dir).expect("create plan dir");
    std::fs::write(
        session_dir.join("demo-plan.md"),
        "# Demo\n## Steps\n- Run CLI\n## Verification\nOK",
    )
    .expect("write demo-plan.md");

    let path = format!(
        "{}:{}",
        tmp.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    // When
    let mut cmd = tddy_coder_bin();
    cmd.env("PATH", &path);
    cmd.args([
        "--goal",
        "demo",
        "--session-dir",
        session_dir.to_str().unwrap(),
    ]);

    let output = cmd.output().expect("run tddy-coder");
    let stderr = String::from_utf8_lossy(&output.stderr);

    // Then — should NOT fail because "demo" is an invalid goal value.
    assert!(
        !stderr.contains("invalid value 'demo'") && !stderr.contains("'demo' isn't a valid value"),
        "--goal demo should be accepted by the CLI parser, stderr: {}",
        stderr
    );

    let _ = std::fs::remove_dir_all(&tmp);
}

/// AC1: `--goal validate` is accepted by CLI; `--goal validate-refactor` is rejected.
///
/// This test will fail until:
/// - "validate" is added to the value_parser in CLI Args struct
/// - "validate-refactor" is removed from the value_parser
#[test]
fn cli_accepts_validate_goal() {
    // Given
    let session_dir =
        std::env::temp_dir().join(format!("tddy-cli-validate-test-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&session_dir);

    // When -- validate should be recognized by the argument parser
    let mut cmd = tddy_coder_bin();
    cmd.args([
        "--goal",
        "validate",
        "--session-dir",
        session_dir.to_str().expect("temp path"),
    ]);

    let output = cmd.output().expect("run tddy-coder");
    let stderr = String::from_utf8_lossy(&output.stderr);

    // Then
    assert!(
        !stderr.contains("invalid value 'validate'")
            && !stderr.contains("'validate' isn't a valid value"),
        "--goal validate should be accepted by the CLI parser, stderr: {}",
        stderr
    );

    // --goal validate-refactor should be rejected
    let mut cmd2 = tddy_coder_bin();
    cmd2.args(["--goal", "validate-refactor"]);

    let output2 = cmd2.output().expect("run tddy-coder");
    let stderr2 = String::from_utf8_lossy(&output2.stderr);

    assert!(
        stderr2.contains("invalid value") || stderr2.contains("isn't a valid value"),
        "--goal validate-refactor should be rejected by the CLI parser, stderr: {}",
        stderr2
    );
}

/// `--goal update-docs --session-dir <path>` is accepted by CLI.
#[test]
#[cfg(unix)]
fn cli_accepts_update_docs_goal() {
    // Given
    let tmp =
        std::env::temp_dir().join(format!("tddy-cli-update-docs-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).expect("create tmp");
    create_fake_claude_quick_exit(&tmp).expect("create fake claude");
    create_fake_tddy_tools(&tmp).expect("create fake tddy-tools");

    let session_dir = tmp.join("plan");
    std::fs::create_dir_all(&session_dir).expect("create plan dir");

    let path = format!(
        "{}:{}",
        tmp.display(),
        std::env::var("PATH").unwrap_or_default()
    );

    // When
    let mut cmd = tddy_coder_bin();
    cmd.env("PATH", &path);
    cmd.args([
        "--goal",
        "update-docs",
        "--session-dir",
        session_dir.to_str().unwrap(),
    ]);

    let output = cmd.output().expect("run tddy-coder");
    let stderr = String::from_utf8_lossy(&output.stderr);

    // Then
    assert!(
        !stderr.contains("invalid value 'update-docs'")
            && !stderr.contains("'update-docs' isn't a valid value"),
        "--goal update-docs should be accepted by the CLI parser, stderr: {}",
        stderr
    );

    // --goal update-docz should be rejected (typo)
    let mut cmd2 = tddy_coder_bin();
    cmd2.env("PATH", &path);
    cmd2.args(["--goal", "update-docz"]);

    let output2 = cmd2.output().expect("run tddy-coder");
    let stderr2 = String::from_utf8_lossy(&output2.stderr);

    assert!(
        stderr2.contains("invalid value") || stderr2.contains("isn't a valid value"),
        "--goal update-docz should be rejected by the CLI parser, stderr: {}",
        stderr2
    );

    let _ = std::fs::remove_dir_all(&tmp);
}

/// AC2: `--goal refactor --session-dir <path>` is accepted by CLI.
///
/// This test will fail until:
/// - "refactor" is added to the value_parser in CLI Args struct
#[test]
#[cfg(unix)]
fn cli_accepts_refactor_goal() {
    // Given
    let tmp = std::env::temp_dir().join(format!("tddy-cli-refactor-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).expect("create tmp");
    create_fake_claude_quick_exit(&tmp).expect("create fake claude");
    create_fake_tddy_tools(&tmp).expect("create fake tddy-tools");

    let session_dir = tmp.join("plan");
    std::fs::create_dir_all(&session_dir).expect("create plan dir");
    std::fs::write(
        session_dir.join("refactoring-plan.md"),
        "# Refactoring Plan\n## Tasks\n- Rename method\n",
    )
    .expect("write refactoring-plan.md");

    let path = format!(
        "{}:{}",
        tmp.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    // When
    let mut cmd = tddy_coder_bin();
    cmd.env("PATH", &path);
    cmd.args([
        "--goal",
        "refactor",
        "--session-dir",
        session_dir.to_str().unwrap(),
    ]);

    let output = cmd.output().expect("run tddy-coder");
    let stderr = String::from_utf8_lossy(&output.stderr);

    // Then
    assert!(
        !stderr.contains("invalid value 'refactor'")
            && !stderr.contains("'refactor' isn't a valid value"),
        "--goal refactor should be accepted by the CLI parser, stderr: {}",
        stderr
    );

    let _ = std::fs::remove_dir_all(&tmp);
}

/// Log config with file output redirects logs to file (no stderr corruption).
#[test]
#[cfg(unix)]
fn log_config_file_output_redirects_logs() {
    // Given
    let tmp =
        std::env::temp_dir().join(format!("tddy-log-config-file-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).expect("create tmp");
    let debug_file = tmp.join("debug.log");

    let config_yaml = format!(
        r#"
log:
  loggers:
    default:
      output: {{ file: "{}" }}
      format: "{{timestamp}} [{{level}}] [{{target}}] {{message}}"
  default:
    level: debug
    logger: default
"#,
        debug_file.display()
    );
    let config_path = tmp.join("config.yaml");
    std::fs::write(&config_path, config_yaml).expect("write config");

    let script = r#"#!/bin/sh
printf '%s\n' '{"type":"system","session_id":"t1"}'
printf '%s\n' '{"type":"result","result":"","session_id":"t1"}'
exit 0
"#;
    let script_path = tmp.join("agent");
    std::fs::write(&script_path, script).expect("write script");
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&script_path).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&script_path, perms).unwrap();
    }

    create_fake_tddy_tools(&tmp).expect("create fake tddy-tools");

    // When
    let mut cmd = tddy_coder_bin();
    let path = format!(
        "{}:{}",
        tmp.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    cmd.env("PATH", path);
    cmd.args([
        "-c",
        config_path.to_str().unwrap(),
        "--goal",
        "plan",
        "--prompt",
        "test feature",
        "--agent",
        "cursor",
    ]);

    let _output = cmd.output().expect("run tddy-coder");

    // Then
    assert!(debug_file.exists(), "log output file should be created");
    let content = std::fs::read_to_string(&debug_file).expect("read log file");
    assert!(
        content.contains("[DEBUG]"),
        "log file should contain debug-level log entries, got: {}",
        content
    );

    let _ = std::fs::remove_dir_all(&tmp);
}

/// --livekit-token and --livekit-api-key/--livekit-api-secret are mutually exclusive.
#[test]
fn livekit_token_and_api_key_mutually_exclusive() {
    // When
    let mut cmd = tddy_coder_bin();
    cmd.args([
        "--daemon",
        "--livekit-url",
        "ws://localhost:7880",
        "--livekit-token",
        "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJleHAiOjk5OTk5OTk5OSwiaXNzIjoiZGV2a2V5IiwibmJmIjowLCJzdWIiOiJ0ZXN0In0.x",
        "--livekit-room",
        "test",
        "--livekit-identity",
        "server",
        "--livekit-api-key",
        "devkey",
        "--livekit-api-secret",
        "secret",
    ]);

    let output = cmd.output().expect("run tddy-coder");
    let stderr = String::from_utf8_lossy(&output.stderr);

    // Then
    assert!(
        !output.status.success(),
        "providing both --livekit-token and --livekit-api-key/secret should fail"
    );
    assert!(
        stderr.contains("mutually exclusive"),
        "error should mention mutual exclusivity, stderr: {}",
        stderr
    );
}
