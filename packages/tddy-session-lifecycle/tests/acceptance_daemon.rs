//! Acceptance tests for tddy-daemon.
//!
//! These tests define the desired behavior. Some may fail until
//! the full implementation is complete.

use tddy_daemon_kernel::config::DaemonConfig;
use tddy_session_lifecycle::session_reader;

/// No mapped users: an empty `users.yaml`, which a daemon still requires beside its config.
const NO_USERS: &str = "[]\n";

/// Writes `daemon_yaml` and `users_yaml` side by side into a temp dir of this test's own, so no
/// test reads a `users.yaml` another one left in a shared directory.
fn config_in_its_own_dir(
    daemon_yaml: &str,
    users_yaml: &str,
) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("a temp dir for the config");
    let path = dir.path().join("daemon.yaml");
    std::fs::write(&path, daemon_yaml).expect("write daemon.yaml");
    std::fs::write(dir.path().join("users.yaml"), users_yaml).expect("write users.yaml");
    (dir, path)
}

/// Acceptance: Daemon loads YAML config with users and allowed_tools.
#[test]
fn acceptance_config_loads_users_and_tools() {
    // Given
    let yaml = r#"
listen:
  web_port: 8899
  web_host: "0.0.0.0"
allowed_tools:
  - path: "target/debug/tddy-coder"
    label: "tddy-coder (debug)"
  - path: "target/release/tddy-coder"
    label: "tddy-coder (release)"
"#;
    let users = r#"
- github_user: "octocat"
  os_user: "dev1"
- github_user: "torvalds"
  os_user: "dev2"
"#;
    let (_dir, path) = config_in_its_own_dir(yaml, users);

    // When
    let config =
        DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).expect("config should load");

    // Then
    let users = config.users.snapshot();
    assert_eq!(users.len(), 2);
    assert_eq!(users[0].github_user, "octocat");
    assert_eq!(users[0].os_user, "dev1");
    assert_eq!(config.allowed_tools.len(), 2);
    assert_eq!(config.allowed_tools[0].path, "target/debug/tddy-coder");
    assert!(
        config.spawn_mouse,
        "spawn_mouse defaults to true when omitted"
    );
}

/// Acceptance: livekit.common_room is parsed for shared presence room.
#[test]
fn acceptance_config_livekit_common_room() {
    // Given
    let yaml = r#"
listen:
  web_port: 8899
  web_host: "0.0.0.0"
livekit:
  enabled: true
  url: ws://127.0.0.1:7880
  common_room: tddy-lobby
"#;
    let (_dir, path) = config_in_its_own_dir(yaml, NO_USERS);

    // When
    let config =
        DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).expect("config should load");

    // Then
    assert_eq!(
        config.livekit.as_ref().unwrap().common_room.as_deref(),
        Some("tddy-lobby")
    );
}

/// Acceptance: codex_oauth_loopback_proxy_eligible can be disabled in YAML.
#[test]
fn acceptance_config_codex_oauth_loopback_proxy_eligible_false() {
    // Given
    let yaml = r#"
codex_oauth_loopback_proxy_eligible: false
"#;
    let (_dir, path) = config_in_its_own_dir(yaml, NO_USERS);

    // When
    let config =
        DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).expect("config should load");

    // Then
    assert!(!config.codex_oauth_loopback_proxy_eligible);
}

/// Acceptance: spawn_mouse can be disabled in YAML.
#[test]
fn acceptance_config_spawn_mouse_false() {
    // Given
    let yaml = r#"
spawn_mouse: false
"#;
    let (_dir, path) = config_in_its_own_dir(yaml, NO_USERS);

    // When
    let config =
        DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).expect("config should load");

    // Then
    assert!(!config.spawn_mouse);
}

/// Acceptance: GitHub user maps to OS user; unmapped returns None.
#[test]
fn acceptance_user_mapping_github_to_os() {
    // Given
    let users = r#"
- github_user: "octocat"
  os_user: "dev1"
"#;
    let (_dir, path) = config_in_its_own_dir("{}\n", users);
    let config = DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).unwrap();

    // When / Then
    assert_eq!(
        config.os_user_for_github("octocat").as_deref(),
        Some("dev1")
    );
    assert_eq!(config.os_user_for_github("unknown"), None);
}

/// Acceptance: Session reader returns sessions from directory containing .session.yaml.
#[test]
fn acceptance_session_reader_lists_sessions_from_dir() {
    // Given
    let temp = tempfile::tempdir().unwrap();
    let sessions_base = temp.path().to_path_buf();
    let session_dir =
        tddy_core::session_lifecycle::unified_session_dir_path(&sessions_base, "session-123");
    std::fs::create_dir_all(&session_dir).unwrap();
    let metadata = r#"
session_id: "session-123"
project_id: "proj-1"
created_at: "2026-03-19T10:00:00Z"
updated_at: "2026-03-19T10:30:00Z"
status: "active"
repo_path: "/home/dev1/projects/myapp"
pid: 12345
tool: "target/release/tddy-coder"
livekit_room: "daemon-session-123"
"#;
    std::fs::write(session_dir.join(".session.yaml"), metadata).unwrap();

    // When
    let sessions = session_reader::list_sessions_in_dir_on(
        &tddy_fs_testing::DiskFs,
        sessions_base.as_path(),
        &tddy_daemon_kernel::live_sessions::LiveSessions::none(),
    )
    .unwrap();

    // Then
    assert!(
        !sessions.is_empty(),
        "expected at least one session when .session.yaml exists"
    );
    assert_eq!(sessions[0].session_id, "session-123");
    assert_eq!(sessions[0].repo_path, "/home/dev1/projects/myapp");
    assert_eq!(sessions[0].project_id, "proj-1");
}

/// Acceptance: project_storage round-trips projects.yaml.
#[test]
fn acceptance_project_storage_roundtrip() {
    // Given
    let temp = tempfile::tempdir().unwrap();
    let projects_dir = temp.path().join("projects");
    let p = tddy_projects::project_storage::ProjectData {
        project_id: "uuid-1".to_string(),
        name: "my-app".to_string(),
        git_url: "https://github.com/org/repo.git".to_string(),
        main_repo_path: "/home/u/repos/my-app".to_string(),
        main_branch_ref: None,
        remote_name: None,
        host_repo_paths: std::collections::HashMap::new(),
        accounts: Vec::new(),
        local_gh: false,
        home_session_id: None,
        orchestrator_defaults: None,
        lifecycle: Default::default(),
    };

    // When
    tddy_projects::project_storage::add_project_on(
        &tddy_fs_testing::DiskFs,
        &projects_dir,
        p.clone(),
    )
    .unwrap();
    let list =
        tddy_projects::project_storage::read_projects_on(&tddy_fs_testing::DiskFs, &projects_dir)
            .unwrap();

    // Then
    assert_eq!(list.len(), 1);
    assert_eq!(list[0], p);
}

/// Acceptance: Daemon config parses repos_base_path.
#[test]
fn acceptance_config_loads_repos_base_path() {
    // Given
    let yaml = r#"
repos_base_path: "repos"
"#;
    let (_dir, path) = config_in_its_own_dir(yaml, NO_USERS);

    // When
    let config =
        DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).expect("config should load");

    // Then
    assert_eq!(config.repos_base_path.as_deref(), Some("repos"));
    assert_eq!(config.repos_base_path_or_default(), "repos");
}

/// Smoke: tddy-daemon starts and serves /api/config with daemon_mode: true.
#[test]
fn acceptance_daemon_starts_and_serves_config() {
    // Given
    let daemon_bin = tddy_workspace_bins::workspace_bin("tddy-daemon");
    let workspace_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    if !daemon_bin.exists() {
        eprintln!("Skipping: tddy-daemon not built. Run the test with ./test, which builds it");
        return;
    }

    let web_dist = workspace_root.join("packages/tddy-web/dist");
    if !web_dist.exists() || !web_dist.join("index.html").exists() {
        eprintln!("Skipping: tddy-web dist not built. Run: bun run build in packages/tddy-web");
        return;
    }

    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("users.yaml"), NO_USERS).unwrap();
    let config_path = temp.path().join("daemon.yaml");
    let config = format!(
        r#"
listen:
  web_port: 0
  web_host: "127.0.0.1"
web_bundle_path: {}
"#,
        web_dist.display()
    );
    std::fs::write(&config_path, config).unwrap();

    let daemon = std::process::Command::new(&daemon_bin)
        .arg("-c")
        .arg(&config_path)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("spawn tddy-daemon");

    let guard = scopeguard::guard(daemon, |mut p| {
        let _ = p.kill();
        let _ = p.wait();
    });

    // Wait for server to bind (port 0 = ephemeral; we need to find it)
    // tddy-daemon with port 0 would fail - config requires web_port. Use fixed port.
    let port = 18999u16;
    let config_path2 = temp.path().join("daemon2.yaml");
    let config2 = format!(
        r#"
listen:
  web_port: {}
  web_host: "127.0.0.1"
web_bundle_path: {}
allowed_agents:
  - id: codex-acp
    label: "Codex ACP"
"#,
        port,
        web_dist.display()
    );
    std::fs::write(&config_path2, config2).unwrap();

    // When
    drop(guard);
    let daemon2 = std::process::Command::new(&daemon_bin)
        .arg("-c")
        .arg(&config_path2)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("spawn tddy-daemon");

    let _guard2 = scopeguard::guard(daemon2, |mut p| {
        let _ = p.kill();
        let _ = p.wait();
    });

    // Then
    let url = format!("http://127.0.0.1:{}/api/config", port);
    for _ in 0..30 {
        if let Ok(resp) = reqwest::blocking::get(&url) {
            if resp.status().is_success() {
                let json: serde_json::Value = resp.json().unwrap();
                assert_eq!(json.get("daemon_mode"), Some(&serde_json::json!(true)));
                let agents = json
                    .get("allowed_agents")
                    .and_then(|v| v.as_array())
                    .expect("allowed_agents from YAML must appear in /api/config");
                assert!(
                    agents
                        .iter()
                        .any(|a| a.get("id") == Some(&serde_json::json!("codex-acp"))),
                    "expected codex-acp in allowed_agents, got {agents:?}"
                );
                return;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    panic!("tddy-daemon did not serve /api/config with daemon_mode within 6s");
}
