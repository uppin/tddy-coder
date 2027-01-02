//! Acceptance test: managed-codebase Antigravity (`antigravity-cli`) start wires
//! `.agents/mcp_config.json`, `AGENTS.md`, and deduplicated `--add-dir` without leaking `TDDY_*`
//! secrets into `agy`'s own process environment.

#[path = "support/one_goal_recipe.rs"]
mod one_goal_recipe;

use std::path::PathBuf;
use std::sync::Arc;

use one_goal_recipe::OneGoalRecipes;

use tddy_core::session_metadata::read_session_metadata_on;
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_rpc::Request;
use tddy_service_interface::proto::session::{
    ResumeSessionRequest, SessionService as SessionServiceTrait, StartSessionRequest,
};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_testing_commons::wait::{a_capture_showing, PTY_STUB_OUTPUT};

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

const VALID_TOKEN: &str = "valid-token";
const TEST_PROJECT_ID: &str = "test-agy-project";

fn current_os_user() -> String {
    tddy_testing_commons::os_user::this_os_user().name
}

type AConfigAndItsAgents = (
    DaemonConfig,
    Arc<tddy_agent_launch::spec_launch::HostCodingAgents>,
);

fn write_config_with_antigravity_binary(
    stub_binary: &str,
) -> (tempfile::TempDir, AConfigAndItsAgents) {
    let dir = tempfile::tempdir().unwrap();
    let user = current_os_user();
    let config_path = dir.path().join("daemon.yaml");
    std::fs::write(&config_path, "\n").unwrap();
    std::fs::write(
        config_path
            .parent()
            .expect("config parent")
            .join("users.yaml"),
        format!("- github_user: \"{user}\"\n  os_user: \"{user}\"\n"),
    )
    .unwrap();
    let config =
        DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &config_path).expect("config must parse");
    let agents = tddy_session_lifecycle::test_util::coding_agents_with_binaries(
        &tddy_fs_testing::disk_fs(),
        tddy_actions_testing::a_tool_host_with_envs_on(tddy_fs_testing::disk_fs()),
        &[("antigravity", std::path::Path::new(stub_binary))],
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
    .with_workflow_recipes(Arc::new(OneGoalRecipes))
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
        "projects:\n  - project_id: {}\n    name: test-agy-project\n    git_url: \"\"\n    main_repo_path: {}\n",
        TEST_PROJECT_ID,
        repo_path.to_str().unwrap()
    );
    std::fs::write(projects_dir.join("projects.yaml"), yaml).unwrap();
}

fn write_antigravity_probe_stub(dir: &std::path::Path) -> PathBuf {
    let script_path = dir.join("stub_agy.sh");
    tddy_testing_commons::remote_target::write_executable(
        &script_path,
        concat!(
            "#!/bin/sh\n",
            "echo \"ARGV: $@\"\n",
            "echo \"ENV_TDDY_SOCKET=[$TDDY_SOCKET]\"\n",
            // Hold the PTY open like a real agent: a stub that exits at once is reaped before the
            // test's next lookup, and a stopped main leaves the PTY registry the moment it is
            // reaped — its history answering from its recording instead. The test reads this
            // process's output through the live handle, so the process must still be running.
            "exec cat\n",
        ),
    );
    script_path
}

fn assert_overlay_files(overlay_dir: &std::path::Path, phase: &str) {
    let mcp_json_text = std::fs::read_to_string(overlay_dir.join(".agents/mcp_config.json"))
        .unwrap_or_else(|e| panic!("{phase}: overlay .agents/mcp_config.json must exist: {e}"));
    let mcp_json: serde_json::Value = serde_json::from_str(&mcp_json_text)
        .unwrap_or_else(|e| panic!("{phase}: mcp_config.json must be valid JSON: {e}"));
    let server = &mcp_json["mcpServers"]["tddy-tools"];
    let tddy_socket = server["env"]["TDDY_SOCKET"].as_str().unwrap_or("");
    assert!(
        !tddy_socket.is_empty(),
        "{phase}: mcp_config.json must carry non-empty TDDY_SOCKET: {mcp_json}"
    );
    assert_eq!(
        server["timeoutSeconds"],
        serde_json::json!(-1),
        "{phase}: mcp_config.json must set timeoutSeconds: -1: {mcp_json}"
    );
    for tool_name in [
        "WaitSessionWatchEvents",
        "WaitProjectNotifications",
        "WaitForTask",
    ] {
        assert_eq!(
            server["tools"][tool_name]["background"],
            serde_json::json!("always"),
            "{phase}: expected background: always on {tool_name}: {mcp_json}"
        );
    }

    let agents_md = std::fs::read_to_string(overlay_dir.join("AGENTS.md"))
        .unwrap_or_else(|e| panic!("{phase}: overlay AGENTS.md must exist: {e}"));
    assert!(
        !agents_md.trim().is_empty(),
        "{phase}: AGENTS.md must not be empty"
    );

    let hooks_json_text = std::fs::read_to_string(overlay_dir.join(".agents/hooks.json"))
        .unwrap_or_else(|e| panic!("{phase}: overlay .agents/hooks.json must exist: {e}"));
    let hooks_json: serde_json::Value = serde_json::from_str(&hooks_json_text)
        .unwrap_or_else(|e| panic!("{phase}: hooks.json must be valid JSON: {e}"));
    let session_start_cmd = hooks_json["hooks"]["SessionStart"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap_or("");
    assert!(
        session_start_cmd.contains("--protocol antigravity"),
        "{phase}: hooks.json SessionStart command must use antigravity protocol: {hooks_json}"
    );
}

#[tokio::test]
async fn antigravity_managed_workflow_start_and_resume_wires_mcp_and_prompt_overlay() {
    // Given a registered project repo, a stub `agy` binary, and a DaemonSessionHost
    let repo_dir = tempfile::tempdir().expect("repo tempdir");
    create_test_repo_with_origin(repo_dir.path());
    let sessions_tmp = tempfile::tempdir().expect("sessions tempdir");
    register_project(&sessions_tmp.path().join("projects"), repo_dir.path());
    let stub_dir = tempfile::tempdir().expect("stub tempdir");
    let stub = write_antigravity_probe_stub(stub_dir.path());
    let (_cfg_dir, config) = write_config_with_antigravity_binary(stub.to_str().unwrap());
    let manager = Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs()));
    let service = minimal_service_with_manager(
        config,
        sessions_tmp.path().to_path_buf(),
        Arc::clone(&manager),
    );

    // When starting a managed `antigravity-cli` session
    let session_id = service
        .start_session(Request::direct(StartSessionRequest {
            session_token: VALID_TOKEN.to_string(),
            project_id: TEST_PROJECT_ID.to_string(),
            session_type: "antigravity-cli".to_string(),
            recipe: "tdd".to_string(),
            managed_codebase: true,
            sandbox: false,
            ..Default::default()
        }))
        .await
        .expect("managed antigravity-cli StartSession must succeed")
        .into_inner()
        .session_id;

    // Then the stub saw `--add-dir <worktree>/.tddy/agy/<session_id>` once and no TDDY_SOCKET in its own env
    let handle = manager
        .get(&session_id)
        .await
        .expect("session handle must exist");
    let output = a_capture_showing(&handle.capture, "ENV_TDDY_SOCKET=[", PTY_STUB_OUTPUT).await;
    assert!(
        output.contains("ENV_TDDY_SOCKET=[]"),
        "agy process must not receive TDDY_SOCKET directly; got: {output:?}"
    );
    let session_dir = sessions_tmp.path().join("sessions").join(&session_id);
    let meta = read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir)
        .expect("read session metadata");
    let worktree = PathBuf::from(meta.repo_path.expect("session worktree recorded"));
    let overlay_dir = worktree.join(".tddy/agy").join(&session_id);
    let expected_flag = format!("--add-dir {}", overlay_dir.display());
    assert_eq!(
        output.matches(&expected_flag).count(),
        1,
        "start: expected exactly one `{expected_flag}` in ARGV; got: {output:?}"
    );

    // And the overlay holds `.agents/mcp_config.json`, `AGENTS.md`, and `.agents/hooks.json`
    assert_overlay_files(&overlay_dir, "start");

    // When removing those files and resuming the session on a restarted host
    std::fs::remove_file(overlay_dir.join(".agents/mcp_config.json")).expect("remove mcp_config");
    std::fs::remove_file(overlay_dir.join("AGENTS.md")).expect("remove AGENTS.md");
    std::fs::remove_file(overlay_dir.join(".agents/hooks.json")).expect("remove hooks.json");
    drop(handle);
    drop(service);
    drop(manager);

    let (_resumed_cfg_dir, resumed_config) =
        write_config_with_antigravity_binary(stub.to_str().unwrap());
    let resumed_manager = Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs()));
    let resumed_service = minimal_service_with_manager(
        resumed_config,
        sessions_tmp.path().to_path_buf(),
        Arc::clone(&resumed_manager),
    );
    resumed_service
        .resume_session(Request::direct(ResumeSessionRequest {
            session_token: VALID_TOKEN.to_string(),
            session_id: session_id.clone(),
            legacy_connect: false,
        }))
        .await
        .expect("managed antigravity-cli ResumeSession must succeed");

    // Then the resumed launch also sees `--add-dir <overlay_dir>` once, no TDDY_SOCKET leak, and rewritten overlay files
    let resumed_handle = resumed_manager
        .get(&session_id)
        .await
        .expect("resumed session handle must exist");
    let resumed_output = a_capture_showing(
        &resumed_handle.capture,
        "ENV_TDDY_SOCKET=[",
        PTY_STUB_OUTPUT,
    )
    .await;
    assert!(
        resumed_output.contains("ENV_TDDY_SOCKET=[]"),
        "resume: agy process must not receive TDDY_SOCKET directly; got: {resumed_output:?}"
    );
    assert_eq!(
        resumed_output.matches(&expected_flag).count(),
        1,
        "resume: expected exactly one `{expected_flag}` in ARGV; got: {resumed_output:?}"
    );
    assert_overlay_files(&overlay_dir, "resume");
}
