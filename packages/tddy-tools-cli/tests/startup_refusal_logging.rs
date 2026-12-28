//! Acceptance: `tddy-tools` writes every startup refusal reason to `TDDY_TOOLS_LOG_FILE` through a
//! dedicated helper before exiting, while avoiding duplicate stderr lines when logging to stderr
//! (`#session-isolation` 3/5).

#![cfg(unix)]

use std::path::Path;

use serde_json::json;
use tddy_core::session_pointer::SessionPointerOwner;

fn an_exited_process_on_this_host() -> SessionPointerOwner {
    let mut child = std::process::Command::new("true")
        .spawn()
        .expect("spawn true");
    let pid = child.id();
    child.wait().expect("reap");
    SessionPointerOwner {
        pid,
        host: SessionPointerOwner::this_process().host,
    }
}

fn clean_tddy_tools_cmd(cwd: &Path, log_file: Option<&Path>) -> assert_cmd::Command {
    let mut cmd = assert_cmd::Command::new(tddy_workspace_bins::absolute_program(env!(
        "CARGO_BIN_EXE_tddy-tools"
    )));
    for (name, _) in std::env::vars() {
        if name.starts_with("TDDY_") {
            cmd.env_remove(name);
        }
    }
    cmd.current_dir(cwd);
    if let Some(path) = log_file {
        cmd.env("TDDY_TOOLS_LOG_FILE", path);
    }
    cmd
}

#[test]
fn unreadable_session_pointer_refusal_is_written_to_the_log_file_and_stderr() {
    // Given — a dead-owner session pointer file and a configured log file
    let workdir = tempfile::tempdir().expect("workdir");
    let gone = an_exited_process_on_this_host();
    let pointer_path = workdir.path().join("session.json");
    std::fs::write(
        &pointer_path,
        json!({
            "socket": "/run/tddy/dead.sock",
            "repo_dir": workdir.path().to_string_lossy(),
            "owner": { "pid": gone.pid, "host": gone.host },
        })
        .to_string(),
    )
    .expect("write dead pointer");
    let log_file = workdir.path().join("tddy-tools.mcp.log");

    // When — `tddy-tools --mcp` starts with `--session-file` naming that pointer
    let output = clean_tddy_tools_cmd(workdir.path(), Some(&log_file))
        .arg("--mcp")
        .arg("--session-file")
        .arg(&pointer_path)
        .output()
        .expect("run tddy-tools --mcp");

    // Then — exit 1, and both stderr and the log file record the pointer path and refusal reason
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let log_contents = std::fs::read_to_string(&log_file).unwrap_or_default();
    let needle = pointer_path.display().to_string();
    assert!(
        stderr.contains(&needle),
        "expected stderr to name {needle}, got: {stderr:?}"
    );
    assert!(
        log_contents.contains(&needle),
        "expected TDDY_TOOLS_LOG_FILE to name {needle}, got: {log_contents:?}"
    );
    assert!(
        log_contents.contains(&gone.pid.to_string()),
        "expected TDDY_TOOLS_LOG_FILE to include dead owner pid {}, got: {log_contents:?}",
        gone.pid
    );
}

#[test]
fn mcp_startup_error_is_written_to_the_log_file_before_exiting() {
    // Given — a clean working directory, a configured log file, and malformed `TDDY_SUBAGENTS_JSON`
    let workdir = tempfile::tempdir().expect("workdir");
    let log_file = workdir.path().join("tddy-tools.mcp.log");

    // When — `tddy-tools --mcp` starts with malformed `TDDY_SUBAGENTS_JSON`
    let output = clean_tddy_tools_cmd(workdir.path(), Some(&log_file))
        .env("TDDY_SUBAGENTS_JSON", "{not valid json")
        .arg("--mcp")
        .output()
        .expect("run tddy-tools --mcp");

    // Then — exit 1 and the log file explains why `--mcp` refused to start
    assert_eq!(output.status.code(), Some(1));
    let log_contents = std::fs::read_to_string(&log_file).unwrap_or_default();
    assert!(
        log_contents.contains("TDDY_SUBAGENTS_JSON")
            || log_contents.to_lowercase().contains("subagent"),
        "expected TDDY_TOOLS_LOG_FILE to record the malformed TDDY_SUBAGENTS_JSON error, got: {log_contents:?}"
    );
}

#[test]
fn missing_subcommand_and_invalid_flag_are_logged_while_help_is_not() {
    // Given — a clean working directory and three separate log files
    let workdir = tempfile::tempdir().expect("workdir");
    let missing_log = workdir.path().join("missing.log");
    let flag_log = workdir.path().join("flag.log");
    let help_log = workdir.path().join("help.log");

    // When — invoked with no subcommand, with an unknown flag, and with `--help`
    let missing = clean_tddy_tools_cmd(workdir.path(), Some(&missing_log))
        .output()
        .expect("run tddy-tools with no subcommand");
    let bad_flag = clean_tddy_tools_cmd(workdir.path(), Some(&flag_log))
        .arg("--not-a-real-flag")
        .output()
        .expect("run tddy-tools with unknown flag");
    let help = clean_tddy_tools_cmd(workdir.path(), Some(&help_log))
        .arg("--help")
        .output()
        .expect("run tddy-tools --help");

    // Then — missing subcommand and invalid flag exit 2 and log their refusal reasons
    assert_eq!(missing.status.code(), Some(2));
    let missing_contents = std::fs::read_to_string(&missing_log).unwrap_or_default();
    assert!(
        missing_contents.contains("missing subcommand"),
        "expected missing subcommand in log file, got: {missing_contents:?}"
    );

    assert_eq!(bad_flag.status.code(), Some(2));
    let flag_contents = std::fs::read_to_string(&flag_log).unwrap_or_default();
    assert!(
        flag_contents.contains("--not-a-real-flag"),
        "expected invalid flag in log file, got: {flag_contents:?}"
    );

    // And `--help` exits 0 without recording an error in the log file
    assert_eq!(help.status.code(), Some(0));
    let help_contents = std::fs::read_to_string(&help_log).unwrap_or_default();
    assert!(
        !help_contents.contains("ERROR"),
        "--help must not log an ERROR, got: {help_contents:?}"
    );
}

#[test]
fn refusal_without_a_log_file_prints_once_to_stderr() {
    // Given — a dead-owner session pointer file and no `TDDY_TOOLS_LOG_FILE`
    let workdir = tempfile::tempdir().expect("workdir");
    let gone = an_exited_process_on_this_host();
    let pointer_path = workdir.path().join("session.json");
    std::fs::write(
        &pointer_path,
        json!({
            "socket": "/run/tddy/dead.sock",
            "repo_dir": workdir.path().to_string_lossy(),
            "owner": { "pid": gone.pid, "host": gone.host },
        })
        .to_string(),
    )
    .expect("write dead pointer");

    // When — `tddy-tools --mcp --session-file <pointer>` starts without `TDDY_TOOLS_LOG_FILE`
    let output = clean_tddy_tools_cmd(workdir.path(), None)
        .arg("--mcp")
        .arg("--session-file")
        .arg(&pointer_path)
        .output()
        .expect("run tddy-tools --mcp");

    // Then — exit 1 and the pointer path appears exactly once on stderr (no duplicate line)
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let needle = pointer_path.display().to_string();
    assert_eq!(
        stderr.matches(&needle).count(),
        1,
        "expected pointer refusal once on stderr, got: {stderr:?}"
    );
}

#[test]
fn a_non_restructure_subcommand_runs_with_an_unresolvable_git_bin() {
    // Given — `TDDY_GIT_BIN` naming a path no working directory can resolve (absolute, nowhere),
    // as a daemon that spawns this binary as another OS user hands a runfiles-relative value the
    // user's home cannot resolve
    let workdir = tempfile::tempdir().expect("workdir");
    let tools = tempfile::tempdir().expect("tools dir");

    // When — `list-models`, which never runs git, is served
    let output = clean_tddy_tools_cmd(workdir.path(), None)
        .env("TDDY_GIT_BIN", "/nonexistent/tddy-git-stub")
        .args(["list-models", "--agent", "claude-cli", "--tools-dir"])
        .arg(tools.path())
        .output()
        .expect("run tddy-tools list-models");

    // Then — the subcommand runs: its JSON catalogue is on stdout, and no startup refusal about
    // git was printed
    assert!(
        output.status.success(),
        "list-models must run without a usable git: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("cannot resolve git"),
        "no git refusal may reach a subcommand that never runs git, got: {stderr:?}"
    );
    let listed: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("list-models prints its catalogue as JSON");
    assert!(
        listed.get("models").is_some(),
        "expected a models catalogue, got: {listed:?}"
    );
}
