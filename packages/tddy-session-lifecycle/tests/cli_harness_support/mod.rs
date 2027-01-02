//! The fixture the CLI-harness daemon suites (`opencode_cli_session`, `warp_cli_session`) build
//! their daemon from: a real git repo with `origin/main`, a projects registry naming it, a daemon
//! config, a stub binary installed as one CLI harness's agent on the host, and a `DaemonSessionHost` serving a test user.
//!
//! The daemon's coding agents are installed as the daemon runtime installs them (see
//! [`coding_agents_over`]): a CLI harness session is launched from its agent's spec, so a session
//! type the host has no agent for is refused.
//!
//! Every item here is used by at least one suite that declares this module; a suite that uses a
//! subset compiles the rest as dead code, allowed at the module.

// A suite that registers projects without a git URL, or with one, uses the other of the two
// registration helpers; the rest of the module is every suite's.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use tddy_actions_testing::a_tool_host;

use tddy_agent_launch::spec_launch::HostCodingAgents;
use tddy_coding_agent_specs::load_agent_registry;
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_host_service_api::api::agent_sockets::AgentSocketResolver;
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::service_util::set_agent_sockets;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// The session token the host accepts, as the current OS user.
pub const VALID_TOKEN: &str = "valid-token";

/// An OS user with no ssh-agent.
struct NoSshAgent;

impl AgentSocketResolver for NoSshAgent {
    fn socket_for(&self, _os_user: &str) -> Result<Option<PathBuf>, String> {
        Ok(None)
    }
}

/// The OS user the test process runs as — a real, resolvable user (same-user, so the harness spawn
/// needs no privilege drop). Fixtures use this rather than a fabricated name so impersonation
/// resolves during the spawn, as the claude-cli acceptance suite has always done: a generic CLI
/// harness launch resolves the session's OS user for the child's `HOME`/`PATH`.
pub fn current_os_user() -> String {
    tddy_testing_commons::os_user::this_os_user().name
}

/// A daemon config serving the current OS user.
pub fn a_daemon_config() -> DaemonConfig {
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
        dir.path().join("users.yaml"),
        format!("- github_user: \"{user}\"\n  os_user: \"{user}\"\n"),
    )
    .unwrap();
    DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &config_path).expect("config must parse")
}

/// A session host over `sessions_base` serving [`VALID_TOKEN`], with `manager` running its PTYs and
/// the coding agents of [`coding_agents_over`] installed, with `binary` installed as the agent a
/// `session_type` session launches (its spec's binary: `opencode`, `muse`, `warp`, on the host's
/// `PATH`).
///
/// The host has the ssh-agent lookup a daemon installs, which a start on a target asks: it finds none.
pub fn session_host(
    config: DaemonConfig,
    session_type: &str,
    binary: &Path,
    sessions_base: PathBuf,
    manager: Arc<CliSessionManager>,
) -> DaemonSessionHost {
    set_agent_sockets(Arc::new(NoSshAgent));
    let agents = coding_agents_over(&sessions_base);
    let command = session_type.strip_suffix("-cli").unwrap_or(session_type);
    std::os::unix::fs::symlink(binary, sessions_base.join("tool-bin").join(command))
        .expect("the harness binary is installed on the host's PATH");
    let tddy_data_dir = sessions_base.clone();
    let sessions_base_resolver: SessionsBaseResolver =
        Arc::new(move |_| Some(sessions_base.clone()));
    let resolved_user = current_os_user();
    let user_resolver: UserResolver =
        Arc::new(move |token| (token == VALID_TOKEN).then(|| resolved_user.clone()));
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
    .with_session_files(std::sync::Arc::new(
        tddy_session_lifecycle::test_util::NoContextDocuments,
    ))
    .with_launch_scripts(std::sync::Arc::new(
        tddy_session_lifecycle::test_util::NoCachedLaunchScripts,
    ))
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ))
    .with_login_shells(Arc::new(tddy_terminal_rpc::login_shell::OsLoginShells))
    .with_host_git(suite_host_git())
}

include!("../host_git/fixture.rs");

/// The coding agents a daemon keeping its state in `tddy_home` launches from, as the daemon runtime
/// binds them: the agent registry loaded from `<tddyhome>/tools`, resolved against a host whose `PATH`
/// holds the real `tddy-tools` and whose `$HOME` is a directory of the test's. The harness binary
/// itself is installed by [`session_host`].
pub fn coding_agents_over(tddy_home: &Path) -> Arc<HostCodingAgents> {
    let tools_dir = tddy_home.join("tools");
    std::fs::create_dir_all(&tools_dir).unwrap();
    let registry = load_agent_registry(&tddy_fs_testing::DiskFs, &tools_dir)
        .expect("the agent registry loads");
    let tool_bin = tddy_home.join("tool-bin");
    std::fs::create_dir_all(&tool_bin).unwrap();
    match std::os::unix::fs::symlink(tddy_tools_binary(), tool_bin.join("tddy-tools")) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => panic!("tddy-tools is linked into the host's PATH: {e}"),
    }
    let home = tddy_home.join("host-home");
    std::fs::create_dir_all(&home).unwrap();
    Arc::new(HostCodingAgents::new(
        registry,
        Arc::new(
            a_tool_host(std::sync::Arc::new(tddy_fs_testing::DiskFs))
                .with_path(vec![tool_bin])
                .with_home(home)
                .build(),
        ),
    ))
}

/// The real `tddy-tools`, built beside this test binary.
pub fn tddy_tools_binary() -> PathBuf {
    tddy_workspace_bins::bin_exe("tddy-tools")
}

/// A git repo in `dir` with one empty commit on `main`, pushed to an `origin` that is itself.
pub fn create_test_repo_with_origin(dir: &Path) {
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

/// A projects registry in `projects_dir` naming `repo_path` as project `project_id`.
pub fn register_project(projects_dir: &Path, repo_path: &Path, project_id: &str) {
    register_project_with_git_url(projects_dir, repo_path, project_id, "");
}

/// [`register_project`], for a project whose remote is `git_url` — the URL a start's git reaches,
/// and what a target's key is asked about (`#target-key` 1/3).
pub fn register_project_with_git_url(
    projects_dir: &Path,
    repo_path: &Path,
    project_id: &str,
    git_url: &str,
) {
    std::fs::create_dir_all(projects_dir).unwrap();
    let yaml = format!(
        "projects:\n  - project_id: {project_id}\n    name: {project_id}\n    git_url: \"{git_url}\"\n    main_repo_path: {}\n",
        repo_path.to_str().unwrap()
    );
    std::fs::write(projects_dir.join("projects.yaml"), yaml).unwrap();
}
