//! The fixture the project-home acceptance suites build their daemon from: a real git repo with
//! `origin/main`,
//! a projects registry naming it, a stub `claude` that echoes its argv and stays alive, and a
//! `DaemonSessionHost` serving the current OS user. Each suite keeps its own `World` over these.
//!
//! Every item here is used by both suites, so neither test binary carries dead code.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use tddy_daemon_auth_session_tokens::{SessionTokens, StandaloneKeyDirectory};
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_github_session_token::{Ed25519SigningKey, GitHubUser, SessionTokenSigner};
use tddy_rpc::Request;
use tddy_service_interface::proto::session::{
    EnsureProjectHomeSessionRequest, EnsureProjectHomeSessionResponse,
    SessionService as SessionServiceTrait, StartSessionRequest,
};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

pub const PROJECT_ID: &str = "proj-home";

/// This daemon's signing identity. A main's agent is given a credential of its own, minted under the
/// verified caller, so the daemon must be able to verify the caller's token and sign the agent's.
pub fn this_daemons_session_tokens() -> &'static SessionTokens {
    static TOKENS: OnceLock<SessionTokens> = OnceLock::new();
    TOKENS.get_or_init(|| {
        SessionTokens::new(
            SessionTokenSigner::new(Ed25519SigningKey::from_bytes(&[1; 32])),
            Arc::new(StandaloneKeyDirectory),
        )
    })
}

/// The credential the browser presents, signed with [`this_daemons_session_tokens`]'s key. Minted
/// once and shared, because the requests and the daemon's user resolver have to agree on the very
/// same string.
pub fn a_caller_token() -> &'static str {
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

/// A daemon serving one project: what a suite's `World` holds, beside the project's repo.
pub struct HomeDaemon {
    /// Shared, with its sandbox RPC bridge installed as the daemon runtime installs it, so a
    /// sandboxed main's jail can reach it (`#agent-tools 5/12`).
    pub service: Arc<DaemonSessionHost>,
    #[allow(dead_code)]
    pub manager: Arc<CliSessionManager>,
    pub data: tempfile::TempDir,
    _stub: tempfile::TempDir,
    _cfg: tempfile::TempDir,
}

/// A daemon over one project on `repo` (`origin/main` as its main branch ref) whose registry row
/// carries `extra_row_yaml` (e.g. a `home_session_id:` line), with `extra_config_yaml` appended to
/// its daemon config (e.g. a `project_home:` block).
// Used by the other project-home suites sharing this module; not every suite calls it.
#[allow(dead_code)]
pub fn a_home_daemon(repo: &Path, extra_row_yaml: &str, extra_config_yaml: &str) -> HomeDaemon {
    // A host with no coding agents refuses every agent session, so a home daemon always has them.
    build_home_daemon(
        repo,
        "    main_branch_ref: origin/main\n",
        extra_row_yaml,
        extra_config_yaml,
        true,
        |host, _| host,
    )
}

/// [`a_home_daemon`] over a project whose row stores **no** `main_branch_ref` — the normal state
/// `CreateProject` writes. The default branch is a runtime-resolvable property: the daemon resolves
/// it live from the repository (`origin/master`, then `origin/main`, then the remote's `HEAD`).
// Used by the other project-home suites sharing this module; not every suite calls it.
#[allow(dead_code)]
pub fn a_home_daemon_without_stored_main_branch(repo: &Path) -> HomeDaemon {
    build_home_daemon(repo, "", "", "", true, |host, _| host)
}

/// [`a_home_daemon`] that also keeps a project notification log and session watches over its data
/// directory (`#activity-wake` 3/3), returned so a suite can create a watch as the watch tools do.
// Used by the suite on the reaper's live-watch hold; the others include this module too.
#[allow(dead_code)]
pub fn a_home_daemon_keeping_session_watches(
    repo: &Path,
    extra_row_yaml: &str,
    extra_config_yaml: &str,
) -> (
    HomeDaemon,
    Arc<tddy_session_activity::session_watches::SessionWatchStore>,
    Arc<tddy_session_activity::project_notification_log::ProjectNotificationLog>,
) {
    let kept = std::sync::Mutex::new(None);
    let home = build_home_daemon(
        repo,
        "    main_branch_ref: origin/main\n",
        extra_row_yaml,
        extra_config_yaml,
        true,
        |host, data| {
            let base = data.to_path_buf();
            let log = Arc::new(
                tddy_session_activity::project_notification_log::ProjectNotificationLog::open_on(
                    tddy_fs_testing::disk_fs(),
                    data,
                    Arc::new(move |_os_user: &str| Some(base.clone())),
                )
                .expect("the notification log opens"),
            );
            let watches = Arc::new(
                tddy_session_activity::session_watches::SessionWatchStore::open_on(
                    tddy_fs_testing::disk_fs(),
                    data,
                )
                .expect("the session watches open"),
            );
            *kept.lock().unwrap() = Some((Arc::clone(&watches), Arc::clone(&log)));
            let following = tddy_session_activity::session_watches::logged::LoggedSessionWatches {
                store: watches,
                log: Arc::clone(&log),
            };
            host.with_project_notification_log(log)
                .with_session_watches(Arc::new(following))
        },
    );
    let (watches, log) = kept
        .lock()
        .unwrap()
        .take()
        .expect("the watches were installed");
    (home, watches, log)
}

/// [`a_home_daemon`] with the daemon's coding agents installed, as the daemon runtime installs
/// them: the agent registry, resolved against a host whose `PATH` holds the stub `claude` and the
/// real `tddy-tools`. A sandboxed main is launched from the `claude` tool definition and needs them.
// Used by the suite that sets a main up in a sandbox; the others include this module too.
#[allow(dead_code)]
pub fn a_home_daemon_with_coding_agents(
    repo: &Path,
    extra_row_yaml: &str,
    extra_config_yaml: &str,
    install: impl FnOnce(DaemonSessionHost) -> DaemonSessionHost,
) -> HomeDaemon {
    build_home_daemon(
        repo,
        "    main_branch_ref: origin/main\n",
        extra_row_yaml,
        extra_config_yaml,
        true,
        |host, _| install(host),
    )
}

/// [`a_home_daemon`] over a project whose remote is on GitHub and read through the host's `gh`, on a
/// daemon that watches the trunks of its orchestrators' projects (`#orchestra` 5/9). Nothing is
/// polled: the watch's driving task is never started, so only its subscriptions are observable.
// Used by the orchestrator suite; the others include this module too.
#[allow(dead_code)]
pub fn a_home_daemon_watching_trunks(repo: &Path) -> HomeDaemon {
    build_home_daemon(
        repo,
        "    main_branch_ref: origin/main\n",
        "",
        "",
        true,
        |host, data| {
            let projects_dir = data.join("projects");
            let mut rows = tddy_projects::project_storage::read_projects_on(
                &tddy_fs_testing::DiskFs,
                &projects_dir,
            )
            .expect("the registry reads");
            for row in &mut rows {
                row.git_url = "https://github.com/acme/app.git".to_string();
                row.local_gh = true;
            }
            tddy_projects::project_storage::write_projects_on(
                &tddy_fs_testing::DiskFs,
                &projects_dir,
                &rows,
            )
            .expect("the registry is written");
            host.with_trunk_watch(
                Arc::new(
                    tddy_session_activity::session_notifications::SessionNotificationBus::new(),
                ),
                Arc::new(tddy_session_lifecycle::connection_service::HostLiveness::new()),
                tddy_git_testing::no_git_plumbing(),
                tddy_session_lifecycle::test_util::a_github_never_read(),
            )
        },
    )
}

fn build_home_daemon(
    repo: &Path,
    main_branch_ref_line: &str,
    extra_row_yaml: &str,
    extra_config_yaml: &str,
    coding_agents: bool,
    customise: impl FnOnce(DaemonSessionHost, &Path) -> DaemonSessionHost,
) -> HomeDaemon {
    let data = tempfile::tempdir().unwrap();
    write_project_registry_with_branch(data.path(), repo, main_branch_ref_line, extra_row_yaml);
    let stub = tempfile::tempdir().unwrap();
    let claude = write_argv_and_env_script(stub.path());
    let (cfg, config) = write_daemon_config(extra_config_yaml);
    let manager = Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs()));
    let mut host =
        minimal_service_with_manager(config, data.path().to_path_buf(), Arc::clone(&manager));
    if coding_agents {
        let tools_dir = std::fs::canonicalize(stub.path()).unwrap();
        std::os::unix::fs::symlink(tddy_tools_binary(), tools_dir.join("tddy-tools")).unwrap();
        // The stub stands for `claude` — and for `codex`, whose children the back-channel suite
        // starts — on the declared `PATH`.
        std::os::unix::fs::symlink(&claude, tools_dir.join("claude")).unwrap();
        std::os::unix::fs::symlink(&claude, tools_dir.join("codex")).unwrap();
        let registry = tddy_coding_agent_specs::load_agent_registry(
            &tddy_fs_testing::DiskFs,
            &data.path().join("tools"),
        )
        .expect("the agent registry loads");
        host = host.with_coding_agents(Arc::new(
            tddy_agent_launch::spec_launch::HostCodingAgents::new(
                registry,
                Arc::new(APathHost(vec![tools_dir])),
            ),
        ));
    }
    let service = Arc::new(customise(host, data.path()));
    service.install_sandbox_rpc_bridge();
    HomeDaemon {
        service,
        manager,
        data,
        _stub: stub,
        _cfg: cfg,
    }
}

/// The real `tddy-tools`, built beside this test binary.
fn tddy_tools_binary() -> PathBuf {
    tddy_workspace_bins::bin_exe("tddy-tools")
}

/// A tool host with a declared `PATH` over the real filesystem: nothing of the real machine's `PATH`
/// or `TDDY_*_BINARY` variables reaches resolution.
struct APathHost(Vec<PathBuf>);

impl tddy_actions_contract::ToolHost for APathHost {
    fn env_var(&self, _name: &str) -> Option<String> {
        None
    }

    fn path_dirs(&self) -> Vec<PathBuf> {
        self.0.clone()
    }

    fn is_executable_file(&self, path: &Path) -> bool {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }

    fn canonicalize(&self, path: &Path) -> std::io::Result<PathBuf> {
        std::fs::canonicalize(path)
    }
}

/// `EnsureProjectHomeSession` for the project, as the caller: with `start`, set main up (or replace
/// it); without, reach the recorded main.
pub async fn ensure_main(
    service: &DaemonSessionHost,
    start: Option<StartSessionRequest>,
) -> Result<EnsureProjectHomeSessionResponse, tddy_rpc::Status> {
    service
        .ensure_project_home_session(Request::direct(EnsureProjectHomeSessionRequest {
            session_token: a_caller_token().to_string(),
            project_id: PROJECT_ID.to_string(),
            daemon_instance_id: String::new(),
            start,
        }))
        .await
        .map(|r| r.into_inner())
}

pub fn git(cwd: &Path, args: &[&str]) -> String {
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

/// The OS user the test process runs as, which the sessions run as.
pub fn current_os_user() -> String {
    tddy_testing_commons::os_user::this_os_user().name
}

/// A repo on `main` with one commit, pushed to an `origin` that is itself.
pub fn a_repo_with_origin_main() -> tempfile::TempDir {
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

fn write_project_registry_with_branch(
    data: &Path,
    repo: &Path,
    main_branch_ref_line: &str,
    extra_row_yaml: &str,
) {
    let projects = data.join("projects");
    std::fs::create_dir_all(&projects).unwrap();
    std::fs::write(
        projects.join("projects.yaml"),
        format!(
            "projects:\n  - project_id: {PROJECT_ID}\n    name: home\n    git_url: \"\"\n    main_repo_path: {}\n{main_branch_ref_line}{extra_row_yaml}",
            repo.display()
        ),
    )
    .unwrap();
}

fn write_daemon_config(extra_yaml: &str) -> (tempfile::TempDir, DaemonConfig) {
    let dir = tempfile::tempdir().unwrap();
    let user = current_os_user();
    let yaml = format!(
        r#"
{extra_yaml}"#
    );
    let config_path = dir.path().join("daemon.yaml");
    std::fs::write(&config_path, yaml).unwrap();
    std::fs::write(
        dir.path().join("users.yaml"),
        format!("- github_user: \"{user}\"\n  os_user: \"{user}\"\n"),
    )
    .unwrap();
    let config =
        DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &config_path).expect("config must parse");
    (dir, config)
}

fn minimal_service_with_manager(
    config: DaemonConfig,
    sessions_base: PathBuf,
    manager: Arc<CliSessionManager>,
) -> DaemonSessionHost {
    let tddy_data_dir = sessions_base.clone();
    let sessions_base_resolver: SessionsBaseResolver =
        Arc::new(move |_| Some(sessions_base.clone()));
    let resolved_user = current_os_user();
    let user_resolver: UserResolver =
        Arc::new(move |token| (token == a_caller_token()).then(|| resolved_user.clone()));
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
        tddy_agent_launch::host_coding_agents::no_coding_agents(std::sync::Arc::new(
            tddy_actions_testing::a_tool_host(tddy_fs_testing::disk_fs()).build(),
        )),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_session_files(std::sync::Arc::new(
        tddy_session_lifecycle::test_util::NoContextDocuments,
    ))
    .with_workflow_recipes(std::sync::Arc::new(
        tddy_session_lifecycle::test_util::NoKnownRecipes,
    ))
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ))
    .with_session_tokens(this_daemons_session_tokens().clone())
    .with_host_git(suite_host_git())
    .with_session_tools(suite_session_tools())
}

include!("../host_git/fixture.rs");
include!("../session_tools/fixture.rs");

/// The stub `claude`'s last line. A test that reads what the stub echoed waits for this one: a
/// capture that shows any earlier line may still lack the lines after it.
pub const STUB_ECHOED_ALL: &str = "STUB ECHOED ALL";

/// Executable stub that dumps its argv, `TDDY_SOCKET` and the `TDDY_REMOTE_*` transport, then stays alive like an agent
/// waiting for input — so a started main is still running when it is ensured again, and the idle
/// reaper (which only considers live processes) is not racing a process exit. `cat` ends when the
/// session is stopped (SIGTERM) or its terminal closes.
///
/// The `ENVDUMP` variables are read from the `tddy-tools` server's `env` block in the MCP config the
/// agent was launched with (`--mcp-config`): the agent's own environment carries no `TDDY_*`, its
/// tool server's does. The `ENVDUMPENV` variables are read from the agent process's own environment,
/// which is what its shell and its MCP children inherit.
fn write_argv_and_env_script(dir: &Path) -> PathBuf {
    let script_path = dir.join("stub_claude_argv_env.sh");
    let dump = |key: &str| {
        format!(
            "echo \"ENVDUMP {key}=[$(sed -n 's/.*\"{key}\": *\"\\([^\"]*\\)\".*/\\1/p' \"$cfg\" 2>/dev/null)]\"\n"
        )
    };
    let dump_env = |key: &str| format!("echo \"ENVDUMPENV {key}=[${key}]\"\n");
    tddy_testing_commons::remote_target::write_executable(
        &script_path,
        &[
            "#!/bin/sh\n".to_string(),
            "echo \"ARGV: $@\"\n".to_string(),
            "cfg=\"\"; prev=\"\"\n".to_string(),
            "for a in \"$@\"; do if [ \"$prev\" = \"--mcp-config\" ]; then cfg=\"$a\"; fi; prev=\"$a\"; done\n".to_string(),
            dump("TDDY_SOCKET"),
            dump("TDDY_REMOTE_SESSION_ID"),
            dump("TDDY_REMOTE_SESSION_TOKEN"),
            dump("TDDY_REMOTE_DAEMON_URL"),
            dump("TDDY_REMOTE_DAEMON_SOCKET"),
            dump_env("TDDY_REMOTE_SESSION_ID"),
            dump_env("TDDY_REMOTE_SESSION_TOKEN"),
            dump_env("TDDY_REMOTE_SESSION_TOKEN_FILE"),
            dump_env("TDDY_REMOTE_DAEMON_URL"),
            dump_env("TDDY_REMOTE_DAEMON_SOCKET"),
            format!("echo \"{STUB_ECHOED_ALL}\"\n"),
            "exec cat >/dev/null\n".to_string(),
        ]
        .concat(),
    );
    script_path
}
