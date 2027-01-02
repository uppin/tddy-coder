//! Acceptance test: `antigravity-cli` orchestrator (`project-home` / `EnsureProjectHomeSession`)
//! starts and resumes with fail-closed `--settings` permissions, MCP + prompt overlay, and
//! `--orchestrator-guard` in its `PreToolUse` hook.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use pretty_assertions::assert_eq;
use tddy_core::session_metadata::{read_session_metadata_on, write_session_metadata_on};
use tddy_daemon_auth_session_tokens::{SessionTokens, StandaloneKeyDirectory};
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_github_session_token::{Ed25519SigningKey, GitHubUser, SessionTokenSigner};
use tddy_rpc::Request;
use tddy_service_interface::proto::session::{
    EnsureProjectHomeSessionRequest, SessionService as SessionServiceTrait, StartSessionRequest,
};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_testing_commons::wait::{a_capture_showing, PTY_STUB_OUTPUT};

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

const TEST_PROJECT_ID: &str = "proj-agy-home";

include!("session_tools/fixture.rs");

fn current_os_user() -> String {
    tddy_testing_commons::os_user::this_os_user().name
}

fn this_daemons_session_tokens() -> &'static SessionTokens {
    static TOKENS: OnceLock<SessionTokens> = OnceLock::new();
    TOKENS.get_or_init(|| {
        SessionTokens::new(
            SessionTokenSigner::new(Ed25519SigningKey::from_bytes(&[1; 32])),
            Arc::new(StandaloneKeyDirectory),
        )
    })
}

fn a_caller_token() -> &'static str {
    static TOKEN: OnceLock<String> = OnceLock::new();
    TOKEN.get_or_init(|| {
        this_daemons_session_tokens()
            .signer()
            .mint_access(&GitHubUser {
                id: 4242,
                login: current_os_user(),
                avatar_url: "https://avatars.githubusercontent.com/u/4242?v=4".to_string(),
                name: "Test User".to_string(),
            })
    })
}

fn git(cwd: &Path, args: &[&str]) -> String {
    let out = tddy_workspace_bins::git_stub::command()
        .args(args)
        .current_dir(cwd)
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "t@t.com")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "t@t.com")
        .output()
        .unwrap_or_else(|e| panic!("git {args:?} failed to run: {e}"));
    assert!(
        out.status.success(),
        "git {args:?} in {cwd:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn a_repo_with_origin_main() -> tempfile::TempDir {
    let repo = tempfile::tempdir().unwrap();
    git(repo.path(), &["init", "-q", "-b", "main"]);
    git(
        repo.path(),
        &["commit", "-q", "--allow-empty", "-m", "init"],
    );
    git(
        repo.path(),
        &["remote", "add", "origin", repo.path().to_str().unwrap()],
    );
    git(repo.path(), &["push", "-q", "-u", "origin", "main"]);
    repo
}

fn write_project_registry(data: &Path, repo: &Path) {
    let projects = data.join("projects");
    std::fs::create_dir_all(&projects).unwrap();
    std::fs::write(
        projects.join("projects.yaml"),
        format!(
            "projects:\n  - project_id: {TEST_PROJECT_ID}\n    name: home\n    git_url: \"\"\n    main_repo_path: {}\n    main_branch_ref: origin/main\n",
            repo.display()
        ),
    )
    .unwrap();
}

fn write_daemon_config() -> (tempfile::TempDir, DaemonConfig) {
    let dir = tempfile::tempdir().unwrap();
    let user = current_os_user();
    let config_path = dir.path().join("daemon.yaml");
    std::fs::write(&config_path, "\n").unwrap();
    std::fs::write(
        dir.path().join("users.yaml"),
        format!("- github_user: \"{user}\"\n  os_user: \"{user}\"\n"),
    )
    .unwrap();
    let config =
        DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &config_path).expect("config must parse");
    (dir, config)
}

fn write_antigravity_orchestrator_stub(dir: &Path) -> PathBuf {
    let script_path = dir.join("stub_agy_orch.sh");
    tddy_testing_commons::remote_target::write_executable(
        &script_path,
        concat!(
            "#!/bin/sh\n",
            "echo \"ARGV: $@\"\n",
            "echo \"AGY_STUB_READY\"\n",
            "exec cat >/dev/null\n",
        ),
    );
    script_path
}

fn extract_argv_line(captured: &str) -> &str {
    let start = captured.find("ARGV: ").expect("stub must echo ARGV:") + "ARGV: ".len();
    let rest = &captured[start..];
    rest[..rest.find(['\r', '\n']).unwrap_or(rest.len())].trim_end()
}

#[tokio::test]
async fn antigravity_orchestrator_starts_and_resumes_with_settings_mcp_prompt_and_guard() {
    // Given a registered project repo, stub `agy`, and DaemonSessionHost configured with coding agents
    let repo = a_repo_with_origin_main();
    let sessions_tmp = tempfile::tempdir().expect("sessions tempdir");
    write_project_registry(sessions_tmp.path(), repo.path());
    let stub_dir = tempfile::tempdir().expect("stub tempdir");
    let stub = write_antigravity_orchestrator_stub(stub_dir.path());
    let (_cfg_dir, config) = write_daemon_config();
    let manager = Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs()));
    let sessions_base = sessions_tmp.path().to_path_buf();
    let sessions_base_resolver: SessionsBaseResolver =
        Arc::new(move |_| Some(sessions_base.clone()));
    let resolved_user = current_os_user();
    let user_resolver: UserResolver =
        Arc::new(move |token| (token == a_caller_token()).then(|| resolved_user.clone()));
    let agents = tddy_session_lifecycle::test_util::coding_agents_with_binaries(
        &tddy_fs_testing::disk_fs(),
        tddy_actions_testing::a_tool_host_with_envs_on(tddy_fs_testing::disk_fs()),
        &[("antigravity", stub.as_path())],
    );
    let service = Arc::new(
        DaemonSessionHost::new(
            tddy_fs_testing::disk_fs(),
            config.clone(),
            sessions_base_resolver,
            sessions_tmp.path().to_path_buf(),
            user_resolver,
            None,
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
            tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&config),
            Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
            Arc::clone(&manager),
            agents,
            tddy_session_lifecycle_testing::a_host_assembly(),
        )
        .with_session_files(std::sync::Arc::new(
            tddy_session_lifecycle::test_util::NoContextDocuments,
        ))
        .with_harness_profiles(std::sync::Arc::new(
            tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
        ))
        .with_session_tokens(this_daemons_session_tokens().clone())
        .with_host_git(tddy_git_testing::repo_git())
        .with_session_tools(suite_session_tools()),
    );
    service.install_sandbox_rpc_bridge();

    // When setting up the project's main session on `antigravity-cli`
    let started = service
        .ensure_project_home_session(Request::direct(EnsureProjectHomeSessionRequest {
            session_token: a_caller_token().to_string(),
            project_id: TEST_PROJECT_ID.to_string(),
            daemon_instance_id: String::new(),
            start: Some(StartSessionRequest {
                session_type: "antigravity-cli".to_string(),
                ..Default::default()
            }),
        }))
        .await
        .expect("antigravity-cli project-home Start must succeed")
        .into_inner();
    let session_id = started
        .session
        .expect("started session returned")
        .session_id;

    // Then the stub saw `--settings <session_dir>/agy-settings.json` and `--add-dir <overlay>` (no `--append-system-prompt-file`)
    let handle = manager
        .get(&session_id)
        .await
        .expect("running session handle must exist");
    let output = a_capture_showing(&handle.capture, "AGY_STUB_READY", PTY_STUB_OUTPUT).await;
    let argv = extract_argv_line(&output);

    let session_dir = sessions_tmp.path().join("sessions").join(&session_id);
    let meta = read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir)
        .expect("read session metadata");
    let home_worktree = PathBuf::from(meta.repo_path.clone().expect("home worktree recorded"));
    let settings_path = session_dir.join("agy-settings.json");
    let expected_settings_flag = format!("--settings {}", settings_path.display());
    assert!(
        argv.contains(&expected_settings_flag),
        "expected `{expected_settings_flag}` in ARGV; got: {argv:?}"
    );
    let overlay_dir = home_worktree.join(".tddy/agy").join(&session_id);
    let expected_add_dir_flag = format!("--add-dir {}", overlay_dir.display());
    assert_eq!(
        argv.matches(&expected_add_dir_flag).count(),
        1,
        "expected exactly one `{expected_add_dir_flag}` in ARGV; got: {argv:?}"
    );
    assert!(
        !argv.contains("--append-system-prompt-file"),
        "antigravity orchestrator must not receive `--append-system-prompt-file`: {argv:?}"
    );

    // And `agy-settings.json` holds fail-closed permissions, `altScreenMode`, and `trustedWorkspaces`
    let settings_text = std::fs::read_to_string(&settings_path)
        .expect("agy-settings.json must be written in session_dir");
    let settings: serde_json::Value =
        serde_json::from_str(&settings_text).expect("agy-settings.json must parse as JSON");
    assert_eq!(settings["altScreenMode"], serde_json::json!("always"));
    let deny = settings["permissions"]["deny"]
        .as_array()
        .expect("permissions.deny array");
    for forbidden in ["write_file(*)", "command(*)", "execute_url(*)"] {
        assert!(
            deny.iter().any(|v| v.as_str() == Some(forbidden)),
            "expected `{forbidden}` in permissions.deny: {settings}"
        );
    }
    let allow = settings["permissions"]["allow"]
        .as_array()
        .expect("permissions.allow array");
    assert!(
        allow
            .iter()
            .any(|v| v.as_str() == Some("mcp(tddy-tools/*)")),
        "expected `mcp(tddy-tools/*)` in permissions.allow: {settings}"
    );
    let trusted = settings["trustedWorkspaces"]
        .as_array()
        .expect("trustedWorkspaces array");
    let raw_wt = home_worktree.to_string_lossy().into_owned();
    let canonical_wt = std::fs::canonicalize(&home_worktree)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| raw_wt.clone());
    assert!(
        trusted
            .iter()
            .any(|v| v.as_str() == Some(raw_wt.as_str()) || v.as_str() == Some(canonical_wt.as_str())),
        "expected home worktree `{raw_wt}` (or canonical `{canonical_wt}`) in trustedWorkspaces: {settings}"
    );

    // And the overlay holds `.agents/mcp_config.json`, prompt `AGENTS.md`, and `--orchestrator-guard` hooks
    let mcp_json_text = std::fs::read_to_string(overlay_dir.join(".agents/mcp_config.json"))
        .expect("overlay .agents/mcp_config.json must exist");
    let mcp_json: serde_json::Value =
        serde_json::from_str(&mcp_json_text).expect("mcp_config.json parses");
    // A main's `tddy-tools` reaches this daemon over the `TDDY_REMOTE_*` transport, as a Claude
    // main's does (`an_ensured_mains_tools_reach_this_daemon_as_the_main`): no workflow
    // `TDDY_SOCKET` exists for a project-home session.
    assert!(
        mcp_json["mcpServers"]["tddy-tools"]["env"]["TDDY_REMOTE_DAEMON_SOCKET"]
            .as_str()
            .is_some_and(|s| !s.is_empty()),
        "mcp_config.json must carry non-empty TDDY_REMOTE_DAEMON_SOCKET: {mcp_json}"
    );
    assert_eq!(
        mcp_json["mcpServers"]["tddy-tools"]["env"]["TDDY_REMOTE_SESSION_ID"],
        serde_json::json!(session_id.as_str())
    );
    let agents_md = std::fs::read_to_string(overlay_dir.join("AGENTS.md"))
        .expect("overlay AGENTS.md must exist");
    assert!(
        !agents_md.trim().is_empty()
            && (agents_md.contains("project's home worktree") || agents_md.contains("tddy-tools")),
        "overlay AGENTS.md must carry project-home orchestrator guidance; got: {agents_md:?}"
    );
    let hooks_json_text = std::fs::read_to_string(overlay_dir.join(".agents/hooks.json"))
        .expect("overlay .agents/hooks.json must exist");
    let hooks_json: serde_json::Value =
        serde_json::from_str(&hooks_json_text).expect("hooks.json parses");
    let pre_tool_use_cmd = hooks_json["hooks"]["PreToolUse"].to_string();
    assert!(
        pre_tool_use_cmd.contains("--protocol antigravity")
            && pre_tool_use_cmd.contains("--orchestrator-guard"),
        "PreToolUse hook must run `--protocol antigravity --orchestrator-guard`: {hooks_json}"
    );

    // When stopping and resuming main via EnsureProjectHomeSession (start: None)
    manager.stop_session(&session_id).await;
    let mut stopped_meta = read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir)
        .expect("read metadata to stop");
    stopped_meta.status = "inactive".to_string();
    stopped_meta.pid = None;
    write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &stopped_meta)
        .expect("write inactive metadata");

    let resumed = service
        .ensure_project_home_session(Request::direct(EnsureProjectHomeSessionRequest {
            session_token: a_caller_token().to_string(),
            project_id: TEST_PROJECT_ID.to_string(),
            daemon_instance_id: String::new(),
            start: None,
        }))
        .await
        .expect("antigravity-cli project-home resume must succeed")
        .into_inner();
    assert_eq!(
        resumed
            .session
            .expect("resumed session returned")
            .session_id,
        session_id
    );

    // Then the resumed launch retains `--settings`, `--add-dir`, and `--continue` (or `--conversation`)
    let resume_handle = manager
        .get(&session_id)
        .await
        .expect("resumed session handle must exist");
    let resume_output =
        a_capture_showing(&resume_handle.capture, "AGY_STUB_READY", PTY_STUB_OUTPUT).await;
    let resume_argv = extract_argv_line(&resume_output);
    assert!(
        resume_argv.contains(&expected_settings_flag),
        "resumed ARGV must keep `{expected_settings_flag}`; got: {resume_argv:?}"
    );
    assert!(
        resume_argv.contains(&expected_add_dir_flag),
        "resumed ARGV must keep `{expected_add_dir_flag}`; got: {resume_argv:?}"
    );
    assert!(
        resume_argv.contains("--continue") || resume_argv.contains("--conversation"),
        "resumed ARGV must include `--continue` or `--conversation`; got: {resume_argv:?}"
    );
}
