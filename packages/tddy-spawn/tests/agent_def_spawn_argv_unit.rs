//! A spawned `tddy-coder` resolves `--agent` against the builtins and `<tddyhome>/agents` only —
//! it cannot read this daemon's model registry. So when the daemon resolved the name there, the
//! def travels with the spawn; without it the child would come up as a different agent entirely.
//!
//! It travels as `--agent-def-path <file>`, never as JSON on argv: the def carries the provider
//! credential, and argv is world-readable through `/proc/<pid>/cmdline`.
//!
//! `supervisor_spawn_delegation.rs` pins the argv of an ordinary session; this suite pins only the
//! def hand-over.
//!
//! PRD: docs/ft/web/1-WIP/PRD-2026-08-16-models-and-assistants.md (AC9).

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use tddy_daemon_kernel_config::livekit_creds::LiveKitCreds;
use tddy_discovery_api::api::agent_def::{SpecializedAgentDef, SubagentTool};
use tddy_spawn::api::session_spawn::SpawnOptions;
use tddy_spawn::spawner;

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

fn current_username() -> String {
    std::env::var("USER").expect("USER must be set to resolve the target account")
}

fn a_livekit() -> LiveKitCreds {
    LiveKitCreds {
        url: "ws://127.0.0.1:7880".to_string(),
        api_key: "test-key".to_string(),
        api_secret: "test-secret".to_string(),
        common_room: None,
        daemon_instance_id: None,
    }
}

/// A long-running stand-in for `tddy-coder`, so a child plan can be computed against a real
/// executable without starting a session.
fn a_tool_that_stays_alive(dir: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join("fake-tddy-coder.sh");
    std::fs::write(&path, "#!/bin/sh\nsleep 5\n").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// The def a registry assistant projects onto, carrying its provider's credential.
fn a_repo_explorer_def() -> SpecializedAgentDef {
    SpecializedAgentDef {
        name: "repo-explorer".to_string(),
        label: Some("Repo explorer".to_string()),
        model: "qwen3:32b".to_string(),
        base_url: "https://api.fireworks.ai/inference".to_string(),
        api_key: Some("fw-live-secret".to_string()),
        system_prompt: Some("You explore repositories.".to_string()),
        system_prompt_path: None,
        tools: vec![SubagentTool::Read, SubagentTool::Grep],
        max_turns: 10,
        replaces: Vec::new(),
        usage_notes: None,
    }
}

/// A planned child: the argv it would be started with, and the data dir the plan wrote into. The
/// dir is returned so the def file outlives the plan.
struct PlannedChild {
    args: Vec<String>,
    _data_dir: tempfile::TempDir,
}

/// The child plan for `opts`.
fn planned_child(opts: SpawnOptions<'_>) -> PlannedChild {
    let repo = tempfile::tempdir().unwrap();
    let data_dir = tempfile::tempdir().unwrap();
    let tools = tempfile::tempdir().unwrap();
    let tool = a_tool_that_stays_alive(tools.path());
    let args = spawner::plan_session_child_on(
        &tddy_fs_testing::DiskFs,
        &current_username(),
        tool.to_str().unwrap(),
        data_dir.path(),
        repo.path(),
        &a_livekit(),
        opts,
        "info",
        spawner::CHILD_LOG_FORMAT_FALLBACK,
        None,
    )
    .expect("plan the session child")
    .args;
    PlannedChild {
        args,
        _data_dir: data_dir,
    }
}

/// The argv the child would be started with for `opts`.
fn planned_argv(opts: SpawnOptions<'_>) -> Vec<String> {
    planned_child(opts).args
}

/// The value the child receives for `flag`, or `None` when the flag is absent.
fn flag_value<'a>(argv: &'a [String], flag: &str) -> Option<&'a str> {
    argv.iter()
        .position(|a| a == flag)
        .map(|i| argv[i + 1].as_str())
}

// ---------------------------------------------------------------------------
// Specs
// ---------------------------------------------------------------------------

#[test]
fn a_resolved_agent_def_travels_with_the_spawn_so_the_child_can_build_its_backend() {
    // Given
    let def = a_repo_explorer_def();
    let def_json = serde_json::to_string(&def).expect("serialize the def");

    // When
    let planned = planned_child(SpawnOptions {
        new_session_id: Some("session-a"),
        agent: Some("repo-explorer"),
        agent_def_json: Some(&def_json),
        provider_route_json: None,
        ..Default::default()
    });

    // Then — the child is told both the name and where the def that name means here is written
    assert_eq!(flag_value(&planned.args, "--agent"), Some("repo-explorer"));
    let path = flag_value(&planned.args, "--agent-def-path")
        .expect("--agent-def-path must be passed")
        .to_string();
    let carried: SpecializedAgentDef =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("read the handed-over def"))
            .expect("the carried def must round-trip");
    assert_eq!(carried, def);
}

#[test]
fn the_handed_over_def_is_readable_only_by_the_account_the_session_runs_as() {
    // Given a def carrying its provider's credential
    let def_json = serde_json::to_string(&a_repo_explorer_def()).expect("serialize the def");

    // When
    let planned = planned_child(SpawnOptions {
        new_session_id: Some("session-a"),
        agent: Some("repo-explorer"),
        agent_def_json: Some(&def_json),
        provider_route_json: None,
        ..Default::default()
    });

    // Then
    let path = flag_value(&planned.args, "--agent-def-path").expect("--agent-def-path");
    let mode = std::fs::metadata(path)
        .expect("stat the handed-over def")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600, "the def holds a provider credential");
}

#[test]
fn the_credential_the_def_carries_never_appears_on_the_childs_argv() {
    // Given
    let def_json = serde_json::to_string(&a_repo_explorer_def()).expect("serialize the def");

    // When
    let planned = planned_child(SpawnOptions {
        new_session_id: Some("session-a"),
        agent: Some("repo-explorer"),
        agent_def_json: Some(&def_json),
        provider_route_json: None,
        ..Default::default()
    });

    // Then — `/proc/<pid>/cmdline` is world-readable, so nothing secret may be in it
    assert!(
        !planned.args.iter().any(|a| a.contains("fw-live-secret")),
        "the credential leaked onto argv: {:?}",
        planned.args
    );
}

#[test]
fn an_agent_the_child_resolves_for_itself_carries_no_def() {
    // Given / When — a config-allowlist coding backend
    let argv = planned_argv(SpawnOptions {
        new_session_id: Some("session-a"),
        agent: Some("claude"),
        ..Default::default()
    });

    // Then
    assert_eq!(flag_value(&argv, "--agent"), Some("claude"));
    assert_eq!(flag_value(&argv, "--agent-def-path"), None);
}
