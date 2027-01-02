//! Acceptance tests: permission_mode for Claude Code CLI sessions.
//! (PRD: docs/ft/daemon/claude-cli-permission-mode.md)

use std::path::PathBuf;
use std::sync::Arc;

use tddy_daemon_kernel::config::DaemonConfig;
use tddy_rpc::Request;
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;

use tddy_service_interface::proto::session::{
    SessionService as SessionServiceTrait, StartSessionRequest,
};
use tddy_testing_commons::wait::{a_capture_showing, PTY_STUB_OUTPUT};

// ---------------------------------------------------------------------------
// Test helpers (shared with claude_cli_session_acceptance.rs patterns)
// ---------------------------------------------------------------------------

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

const VALID_TOKEN: &str = "valid-token";

/// What the old argv builder produced, now rendered from the `claude` YAML spec's `run.argv`
/// with the production binding (blank values trimmed away, as `harness_template_params`
/// binds them): binary, model, session, permissions, prompt.
#[allow(clippy::too_many_arguments)]
fn spec_claude_argv(
    binary: &str,
    model: &str,
    session_id: &str,
    prompt: Option<&str>,
    permission_mode: Option<&str>,
    dangerously_skip_permissions: bool,
    resume: bool,
) -> Vec<String> {
    let mut flags: Vec<&str> = Vec::new();
    if resume {
        flags.push("resume");
    }
    if dangerously_skip_permissions {
        flags.push("dangerously_skip_permissions");
    }
    tddy_coding_agent_specs::render_run_argv(
        tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()
            .get("claude")
            .expect("the claude spec loads"),
        std::path::Path::new(binary),
        &[
            ("model", model.trim()),
            ("session_id", session_id),
            (
                "permission_mode",
                permission_mode.map(str::trim).unwrap_or(""),
            ),
            ("prompt", prompt.map(str::trim).unwrap_or("")),
        ],
        &flags,
    )
    .expect("the claude argv renders")
}

/// The launch argv a `claude` session runs, rendered from its YAML spec with the stub as its
/// binary: the manager spawns what it is given, so the argv these tests assert on comes from
/// the spec (`packages/tddy-coding-agent-specs/specs/claude.yaml`), as production renders it.
fn a_claude_argv(
    stub: &std::path::Path,
    session_id: &str,
    permission_mode: Option<&str>,
    resume: bool,
) -> Vec<String> {
    let mut flags: Vec<&str> = Vec::new();
    if resume {
        flags.push("resume");
    }
    tddy_coding_agent_specs::render_run_argv(
        tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()
            .get("claude")
            .expect("the claude spec loads"),
        stub,
        &[
            ("model", TEST_MODEL),
            ("session_id", session_id),
            ("permission_mode", permission_mode.unwrap_or("")),
        ],
        &flags,
    )
    .expect("the claude argv renders")
}

const TEST_MODEL: &str = "claude-opus-4-8";
const TEST_PROJECT_ID: &str = "test-project";

/// The OS user the test process runs as — a real, resolvable user (same-user, so the interactive
/// claude-cli spawn needs no privilege drop). Fixtures use this rather than a fabricated name so
/// impersonation resolves during the spawn.
fn current_os_user() -> String {
    tddy_testing_commons::os_user::this_os_user().name
}

/// A daemon config, and the coding agents the host installs: `claude` is the stub.
type AConfigAndItsAgents = (
    DaemonConfig,
    Arc<tddy_agent_launch::spec_launch::HostCodingAgents>,
);

fn write_config_with_binary(stub_binary: &str) -> (tempfile::TempDir, AConfigAndItsAgents) {
    let dir = tempfile::tempdir().unwrap();
    let user = current_os_user();
    let yaml = r#"
allowed_tools:
  - path: /bin/true
    label: true
"#;
    let config_path = dir.path().join("daemon.yaml");
    std::fs::write(&config_path, yaml).unwrap();
    std::fs::write(
        std::path::Path::new(&(config_path))
            .parent()
            .expect("a config directory")
            .join("users.yaml"),
        format!("- github_user: \"{user}\"\n  os_user: \"{user}\"\n"),
    )
    .unwrap();
    let config =
        DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &config_path).expect("config must parse");
    let agents = tddy_session_lifecycle::test_util::coding_agents_with_binaries(
        &tddy_fs_testing::disk_fs(),
        tddy_actions_testing::a_tool_host_with_envs_on(tddy_fs_testing::disk_fs()),
        &[("claude", std::path::Path::new(stub_binary))],
    );
    (dir, (config, agents))
}

fn minimal_service_with_manager(
    (config, agents): AConfigAndItsAgents,
    sessions_base: PathBuf,
    manager: Arc<CliSessionManager>,
) -> DaemonSessionHost {
    let tddy_data_dir = sessions_base.clone();
    let sessions_base_resolver: SessionsBaseResolver =
        Arc::new(move |_| Some(sessions_base.clone()));
    let resolved_user = current_os_user();
    let user_resolver: UserResolver = Arc::new(move |token| {
        if token == VALID_TOKEN {
            Some(resolved_user.clone())
        } else {
            None
        }
    });
    DaemonSessionHost::new(
        tddy_fs_testing::disk_fs(),
        config.clone(),
        sessions_base_resolver,
        tddy_data_dir,
        user_resolver,
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&config),
        Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
        manager,
        agents,
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ))
    .with_host_git(tddy_git_testing::repo_git())
}

fn create_test_repo_with_origin(dir: &std::path::Path) {
    let run = |args: &[&str], envs: &[(&str, &str)]| {
        let mut cmd = tddy_workspace_bins::git_stub::command();
        cmd.args(args).current_dir(dir);
        for (k, v) in envs {
            cmd.env(k, v);
        }
        cmd.output().expect("git command failed");
    };
    let author_env = &[
        ("GIT_AUTHOR_NAME", "Test"),
        ("GIT_AUTHOR_EMAIL", "t@t.com"),
        ("GIT_COMMITTER_NAME", "Test"),
        ("GIT_COMMITTER_EMAIL", "t@t.com"),
    ];
    run(&["init", "-b", "main"], &[]);
    run(&["config", "user.email", "t@t.com"], &[]);
    run(&["config", "user.name", "Test"], &[]);
    run(&["commit", "--allow-empty", "-m", "init"], author_env);
    run(&["remote", "add", "origin", dir.to_str().unwrap()], &[]);
    run(&["push", "-u", "origin", "main"], &[]);
}

fn register_project(projects_dir: &std::path::Path, repo_path: &std::path::Path) {
    std::fs::create_dir_all(projects_dir).unwrap();
    let yaml = format!(
        "projects:\n  - project_id: {}\n    name: test-project\n    git_url: \"\"\n    main_repo_path: {}\n",
        TEST_PROJECT_ID,
        repo_path.to_str().unwrap()
    );
    std::fs::write(projects_dir.join("projects.yaml"), yaml).unwrap();
}

/// [`write_echo_argv_script`] holding the PTY open afterwards, like a real agent: a stub that exits at
/// once is gone from the manager before a test can look it up there.
fn write_echo_argv_then_wait_script(dir: &std::path::Path) -> std::path::PathBuf {
    let script_path = dir.join("stub_claude.sh");
    std::fs::write(
        &script_path,
        "#!/bin/sh\necho \"ARGV: $@\"\nexec cat >/dev/null\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    script_path
}

fn write_echo_argv_script(dir: &std::path::Path) -> std::path::PathBuf {
    let script_path = dir.join("stub_claude.sh");
    std::fs::write(&script_path, "#!/bin/sh\necho \"ARGV: $@\"\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    script_path
}

// ---------------------------------------------------------------------------
// Unit tests — the spec-rendered argv with permission_mode (5th argument)
//
// These tests fully specify the argv layout. The existing tests in
// `claude_cli_session_acceptance.rs` that call build_claude_argv with 4 args
// will also need to be updated during the green phase (they'll fail once the
// 5th parameter is added).
// ---------------------------------------------------------------------------

/// **build_claude_argv_default_permission_mode_is_auto**: when permission_mode is None,
/// the argv must contain `--permission-mode` followed by `auto`.
#[test]
fn build_claude_argv_default_permission_mode_is_auto() {
    // When / Then
    let argv = spec_claude_argv(
        "/usr/local/bin/claude",
        "claude-opus-4-8",
        "test-session",
        None,
        None, // permission_mode not specified → must default to "auto"
        false,
        false,
    );

    let pm_idx = argv
        .iter()
        .position(|a| a == "--permission-mode")
        .expect("argv must contain --permission-mode flag when permission_mode is None");
    assert_eq!(
        argv[pm_idx + 1],
        "auto",
        "default permission_mode must be 'auto'; argv: {:?}",
        argv
    );
}

/// **build_claude_argv_explicit_bypass_permissions**: `Some("bypassPermissions")` is passed
/// as-is to the `--permission-mode` flag.
#[test]
fn build_claude_argv_explicit_bypass_permissions() {
    // When / Then
    let argv = spec_claude_argv(
        "/usr/local/bin/claude",
        "claude-opus-4-8",
        "test-session",
        None,
        Some("bypassPermissions"),
        false,
        false,
    );

    let pm_idx = argv
        .iter()
        .position(|a| a == "--permission-mode")
        .expect("argv must contain --permission-mode flag");
    assert_eq!(
        argv[pm_idx + 1],
        "bypassPermissions",
        "bypassPermissions must be passed through unchanged; argv: {:?}",
        argv
    );
}

/// **build_claude_argv_accept_edits_mode**: `Some("acceptEdits")` is passed as-is.
#[test]
fn build_claude_argv_accept_edits_mode() {
    // When / Then
    let argv = spec_claude_argv(
        "/usr/local/bin/claude",
        "claude-opus-4-8",
        "test-session",
        None,
        Some("acceptEdits"),
        false,
        false,
    );

    let pm_idx = argv
        .iter()
        .position(|a| a == "--permission-mode")
        .expect("argv must contain --permission-mode flag");
    assert_eq!(
        argv[pm_idx + 1],
        "acceptEdits",
        "acceptEdits must be passed through; argv: {:?}",
        argv
    );
}

/// **build_claude_argv_empty_string_defaults_to_auto**: `Some("")` is treated the same as
/// `None` — the mode defaults to `"auto"`.
#[test]
fn build_claude_argv_empty_string_defaults_to_auto() {
    // When / Then
    let argv = spec_claude_argv(
        "/usr/local/bin/claude",
        "claude-opus-4-8",
        "test-session",
        None,
        Some(""),
        false,
        false,
    );

    let pm_idx = argv
        .iter()
        .position(|a| a == "--permission-mode")
        .expect("argv must contain --permission-mode flag for empty permission_mode");
    assert_eq!(
        argv[pm_idx + 1],
        "auto",
        "empty permission_mode must default to 'auto'; argv: {:?}",
        argv
    );
}

/// **build_claude_argv_whitespace_defaults_to_auto**: `Some("   ")` (all whitespace) is
/// trimmed to empty and defaults to `"auto"`.
#[test]
fn build_claude_argv_whitespace_defaults_to_auto() {
    // When / Then
    let argv = spec_claude_argv(
        "/usr/local/bin/claude",
        "claude-opus-4-8",
        "test-session",
        None,
        Some("   "),
        false,
        false,
    );

    let pm_idx = argv
        .iter()
        .position(|a| a == "--permission-mode")
        .expect("argv must contain --permission-mode flag for whitespace permission_mode");
    assert_eq!(
        argv[pm_idx + 1],
        "auto",
        "whitespace-only permission_mode must default to 'auto'; argv: {:?}",
        argv
    );
}

/// **build_claude_argv_permission_mode_before_positional_prompt**: the `--permission-mode`
/// flag and its value must appear in the argv **before** any positional `initial_prompt`
/// argument so the `claude` binary parses flags before positional args.
#[test]
fn build_claude_argv_permission_mode_before_positional_prompt() {
    // When / Then
    let argv = spec_claude_argv(
        "/usr/local/bin/claude",
        "claude-opus-4-8",
        "test-session",
        Some("build a feature"),
        Some("plan"),
        false,
        false,
    );

    let pm_idx = argv
        .iter()
        .position(|a| a == "--permission-mode")
        .expect("argv must contain --permission-mode flag");
    let prompt_idx = argv
        .iter()
        .position(|a| a == "build a feature")
        .expect("argv must contain the positional prompt");
    assert!(
        pm_idx < prompt_idx,
        "--permission-mode (idx {}) must come before positional prompt (idx {}); argv: {:?}",
        pm_idx,
        prompt_idx,
        argv
    );
}

/// **build_claude_argv_permission_mode_appears_once**: regardless of input, `--permission-mode`
/// must appear exactly once in the built argv — no duplicate flags.
#[test]
fn build_claude_argv_permission_mode_appears_once() {
    // When / Then
    let argv = spec_claude_argv(
        "/usr/local/bin/claude",
        "claude-opus-4-8",
        "test-session",
        None,
        Some("auto"),
        false,
        false,
    );

    let count = argv.iter().filter(|a| *a == "--permission-mode").count();
    assert_eq!(
        count, 1,
        "--permission-mode must appear exactly once; argv: {:?}",
        argv
    );
}

// ---------------------------------------------------------------------------
// Integration tests — PTY output verification
// ---------------------------------------------------------------------------

/// **claude_cli_session_pty_argv_includes_default_permission_mode**: when `manager.start()` is
/// called with `permission_mode = None`, the spawned process sees `--permission-mode auto` in
/// its `$@`.
#[tokio::test]
async fn claude_cli_session_pty_argv_includes_default_permission_mode() {
    // Given
    let stub_dir = tempfile::tempdir().unwrap();
    let stub_path = write_echo_argv_script(stub_dir.path());
    let worktree_dir = tempfile::tempdir().unwrap();
    let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
        .with_pty_spawner(tddy_pty_testing::a_pty_spawner());

    // When
    let handle = manager
        .start_with_options(
            "perm-mode-default-pty",
            worktree_dir.path().to_path_buf(),
            "claude-opus-4-8",
            a_claude_argv(&stub_path, "perm-mode-default-pty", None, false),
            "claude-cli",
            None, // initial_prompt
            None,
            Vec::new(),
            Vec::new(),
            None,
        )
        .await
        .expect("start with echo-argv stub and no permission_mode must succeed");

    // Then
    let output = a_capture_showing(&handle.capture, "ARGV:", PTY_STUB_OUTPUT).await;

    assert!(
        output.contains("--permission-mode"),
        "PTY ARGV must include --permission-mode flag; got: {:?}",
        output
    );
    assert!(
        output.contains("auto"),
        "default permission mode must be 'auto' in PTY ARGV; got: {:?}",
        output
    );
}

/// **claude_cli_session_pty_argv_includes_explicit_permission_mode**: when `manager.start()` is
/// called with `permission_mode = Some("bypassPermissions")`, the spawned process sees
/// `--permission-mode bypassPermissions` in its `$@`.
#[tokio::test]
async fn claude_cli_session_pty_argv_includes_explicit_permission_mode() {
    // Given
    let stub_dir = tempfile::tempdir().unwrap();
    let stub_path = write_echo_argv_script(stub_dir.path());
    let worktree_dir = tempfile::tempdir().unwrap();
    let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
        .with_pty_spawner(tddy_pty_testing::a_pty_spawner());

    // When
    let handle = manager
        .start_with_options(
            "perm-mode-bypass-pty",
            worktree_dir.path().to_path_buf(),
            "claude-opus-4-8",
            a_claude_argv(
                &stub_path,
                "perm-mode-bypass-pty",
                Some("bypassPermissions"),
                false,
            ),
            "claude-cli",
            None,
            None,
            Vec::new(),
            Vec::new(),
            None,
        )
        .await
        .expect("start with bypassPermissions must succeed");

    // Then
    let output = a_capture_showing(&handle.capture, "ARGV:", PTY_STUB_OUTPUT).await;

    assert!(
        output.contains("bypassPermissions"),
        "PTY ARGV must include bypassPermissions; got: {:?}",
        output
    );
}

// ---------------------------------------------------------------------------
// RPC wiring test — StartSessionRequest.permission_mode threads to PTY
// ---------------------------------------------------------------------------

/// **start_session_rpc_threads_permission_mode_to_pty**: `StartSession` with
/// `permission_mode = "bypassPermissions"` must pass `--permission-mode bypassPermissions`
/// down to the PTY subprocess. Verifies the full RPC → argv chain.
#[tokio::test]
#[serial_test::serial]
async fn start_session_rpc_threads_permission_mode_to_pty() {
    // Given
    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());

    let sessions_tmp = tempfile::tempdir().unwrap();
    // Register project under {sessions_base}/projects/ — where connection_service looks.
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());

    let stub_dir = tempfile::tempdir().unwrap();
    let stub_path = write_echo_argv_then_wait_script(stub_dir.path());

    let (_cfg_dir, config) = write_config_with_binary(stub_path.to_str().unwrap());

    let shared_manager = Arc::new(
        CliSessionManager::new(tddy_fs_testing::disk_fs())
            .with_pty_spawner(tddy_pty_testing::a_pty_spawner()),
    );
    let service = minimal_service_with_manager(
        config,
        sessions_tmp.path().to_path_buf(),
        Arc::clone(&shared_manager),
    );

    // When
    let resp = service
        .start_session(Request::direct(StartSessionRequest {
            session_token: VALID_TOKEN.to_string(),
            tool_path: String::new(),
            project_id: TEST_PROJECT_ID.to_string(),
            agent: String::new(),
            daemon_instance_id: String::new(),
            recipe: String::new(),
            session_type: "claude-cli".to_string(),
            model: TEST_MODEL.to_string(),
            branch_worktree_intent: String::new(),
            new_branch_name: String::new(),
            selected_integration_base_ref: String::new(),
            selected_branch_to_work_on: String::new(),
            initial_prompt: String::new(),
            permission_mode: "bypassPermissions".to_string(), // NEW FIELD — does not exist yet
            work_queue_parent: String::new(),
            sandbox: false,
            managed_codebase: false,
            specialized_agents: vec![],
            ..Default::default()
        }))
        .await
        .expect("StartSession with permission_mode must succeed");

    // Then
    let session_id = resp.into_inner().session_id;
    let handle = shared_manager
        .get(&session_id)
        .await
        .expect("session must be registered in the shared manager");

    a_capture_showing(&handle.capture, "ARGV:", PTY_STUB_OUTPUT).await;
}

// ---------------------------------------------------------------------------
// Unit tests — exact argv equality (full structure)
// ---------------------------------------------------------------------------

/// **build_claude_argv_exact_structure_default_mode_no_prompt**: complete argv equality for the
/// common case: default permission_mode, no initial_prompt, model present.
/// Defines the canonical arg order: binary --model m --session-id id --permission-mode auto
#[test]
fn build_claude_argv_exact_structure_default_mode_no_prompt() {
    // When / Then
    let argv = spec_claude_argv(
        "/usr/local/bin/claude",
        "claude-opus-4-8",
        "sess-abc",
        None,
        None,
        false,
        false,
    );

    assert_eq!(
        argv,
        vec![
            "/usr/local/bin/claude",
            "--model",
            "claude-opus-4-8",
            "--session-id",
            "sess-abc",
            "--permission-mode",
            "auto",
        ],
        "full argv must be: binary --model m --session-id id --permission-mode auto"
    );
}

/// **build_claude_argv_exact_structure_bypass_with_prompt**: with bypassPermissions and a prompt,
/// the prompt comes last after all flags.
#[test]
fn build_claude_argv_exact_structure_bypass_with_prompt() {
    // When / Then
    let argv = spec_claude_argv(
        "claude",
        "claude-opus-4-8",
        "sess-xyz",
        Some("build the feature"),
        Some("bypassPermissions"),
        false,
        false,
    );

    assert_eq!(
        argv,
        vec![
            "claude",
            "--model",
            "claude-opus-4-8",
            "--session-id",
            "sess-xyz",
            "--permission-mode",
            "bypassPermissions",
            "build the feature",
        ],
        "full argv with prompt: binary --model m --session-id id --permission-mode mode prompt"
    );
}

/// **build_claude_argv_exact_structure_no_model**: when model is empty, --model is omitted but
/// --permission-mode is still present.
#[test]
fn build_claude_argv_exact_structure_no_model() {
    // When / Then
    let argv = spec_claude_argv(
        "claude",
        "", // empty model → --model flag omitted
        "sess-nomodel",
        None,
        None,
        false,
        false,
    );

    assert_eq!(
        argv,
        vec![
            "claude",
            "--session-id",
            "sess-nomodel",
            "--permission-mode",
            "auto",
        ],
        "with empty model: binary --session-id id --permission-mode auto (no --model)"
    );
}

/// **build_claude_argv_plan_mode**: `"plan"` (read-only, no execution) is passed through.
#[test]
fn build_claude_argv_plan_mode() {
    // When / Then
    let argv = spec_claude_argv(
        "claude",
        "claude-opus-4-8",
        "sess-plan",
        None,
        Some("plan"),
        false,
        false,
    );

    let pm_idx = argv
        .iter()
        .position(|a| a == "--permission-mode")
        .expect("argv must contain --permission-mode");
    assert_eq!(
        argv[pm_idx + 1],
        "plan",
        "plan mode must be passed as-is; argv: {:?}",
        argv
    );
}

/// **build_claude_argv_default_mode_string**: `"default"` (the mode named "default", which
/// prompts before every tool use) is distinct from `None` (which becomes `"auto"`).
#[test]
fn build_claude_argv_default_mode_string() {
    // When / Then
    let argv_explicit_default = spec_claude_argv(
        "claude",
        "claude-opus-4-8",
        "sess-default",
        None,
        Some("default"),
        false,
        false,
    );
    let argv_none = spec_claude_argv(
        "claude",
        "claude-opus-4-8",
        "sess-default",
        None,
        None,
        false,
        false,
    );

    let mode_explicit = argv_explicit_default
        .iter()
        .position(|a| a == "--permission-mode")
        .map(|i| argv_explicit_default[i + 1].as_str())
        .unwrap_or("");
    let mode_none = argv_none
        .iter()
        .position(|a| a == "--permission-mode")
        .map(|i| argv_none[i + 1].as_str())
        .unwrap_or("");

    assert_eq!(
        mode_explicit, "default",
        "explicit 'default' mode must be passed through"
    );
    assert_eq!(mode_none, "auto", "None must produce 'auto', not 'default'");
    assert_ne!(
        mode_explicit, mode_none,
        "explicit 'default' mode must differ from the None default ('auto')"
    );
}

// ---------------------------------------------------------------------------
// Integration — resume does not carry a permission_mode flag from prior start
// ---------------------------------------------------------------------------

/// **resume_pty_argv_uses_default_permission_mode**: `manager.resume()` never accepts a
/// permission_mode argument — it always spawns with the default `--permission-mode auto`.
/// This test verifies resume does not accidentally replay the initial permission_mode.
#[tokio::test]
async fn resume_pty_argv_uses_default_permission_mode() {
    // Given
    let stub_dir = tempfile::tempdir().unwrap();
    let stub_path = write_echo_argv_script(stub_dir.path());
    let worktree_dir = tempfile::tempdir().unwrap();
    let manager = CliSessionManager::new(tddy_fs_testing::disk_fs())
        .with_pty_spawner(tddy_pty_testing::a_pty_spawner());

    // Start with bypassPermissions.
    let _h1 = manager
        .start_with_options(
            "perm-resume-test",
            worktree_dir.path().to_path_buf(),
            "claude-opus-4-8",
            a_claude_argv(
                &stub_path,
                "perm-resume-test",
                Some("bypassPermissions"),
                false,
            ),
            "claude-cli",
            None,
            None,
            Vec::new(),
            Vec::new(),
            None,
        )
        .await
        .expect("initial start with bypassPermissions must succeed");

    // When — resume() signature has no permission_mode parameter; always uses the default.
    let handle2 = manager
        .resume(
            "perm-resume-test",
            worktree_dir.path().to_path_buf(),
            "claude-opus-4-8",
            a_claude_argv(&stub_path, "perm-resume-test", None, true),
            "claude-cli",
        )
        .await
        .expect("resume must succeed without permission_mode");

    // Then
    let output = a_capture_showing(&handle2.capture, "ARGV:", PTY_STUB_OUTPUT).await;

    let argv_line = output
        .lines()
        .find(|l| l.trim_start().starts_with("ARGV:"))
        .unwrap_or("");

    assert!(
        argv_line.contains("--permission-mode"),
        "resumed session must still include --permission-mode; ARGV: {:?}",
        argv_line
    );
    assert!(
        argv_line.contains("auto"),
        "resumed session must use 'auto' mode (not bypassPermissions); ARGV: {:?}",
        argv_line
    );
    assert!(
        !argv_line.contains("bypassPermissions"),
        "resume must NOT carry over bypassPermissions from the initial start; ARGV: {:?}",
        argv_line
    );
}
