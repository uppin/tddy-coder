//! A daemon whose `claude` is a stub run in a private tmux — the fixture of the suites that start a
//! tmux-run claude-cli session through `StartSession` and then act on it (`claude_cli_tmux_session_acceptance`,
//! `delete_session`). Moved out of `claude_cli_tmux_session_acceptance.rs` so the delete suite drives
//! the same session (`#tab-hardening` 2/4).
//!
//! Needs the suite to declare `mod support;` beside it: the private tmux and the token are there.
//! Each suite uses a subset, so unused-item warnings are allowed for the module.

#![allow(dead_code)]

#[path = "../close_events_support/mod.rs"]
pub mod close_events;
pub mod close_session;
pub mod scripted_peer;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_cli_sessions::process_start::ProcessStart;
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_rpc::Request;
use tddy_service_interface::proto::session::{
    DeleteSessionRequest, SessionService as SessionServiceTrait, StartSessionRequest,
};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_testing_commons::stub_scripts::{a_stub_agent_script, read_last_appended_argv};
use tddy_testing_commons::wait::eventually;

use crate::support::{this_os_user, PrivateTmux, OBSERVE, VALID_TOKEN};

pub const TEST_MODEL: &str = "claude-opus-4-8";
pub const TEST_PROJECT_ID: &str = "tmux-agent-project";

type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// A daemon whose `claude` is a stub that records what it was launched with, then holds its pane.
pub struct TmuxAgentDaemon {
    pub host: Arc<DaemonSessionHost>,
    pub manager: Arc<CliSessionManager>,
    pub sessions_base: PathBuf,
    pub launches: PathBuf,
    pub environment: PathBuf,
    pub working_directory: PathBuf,
    pub tmux: PrivateTmux,
    _dirs: Vec<tempfile::TempDir>,
    _repo: tempfile::TempDir,
}

pub async fn a_daemon_with_a_private_tmux() -> TmuxAgentDaemon {
    a_daemon_whose_agent(AgentTemperament::HoldsItsPane).await
}

/// How the stub `claude` behaves when its tmux session is killed (tmux sends SIGHUP to the pane).
// Each temperament says what the stub does with its pane; the shared suffix is the point.
#[allow(clippy::enum_variant_names)]
pub enum AgentTemperament {
    /// Reads its pane until it closes.
    HoldsItsPane,
    /// Ignores SIGHUP and never reads its pane, so nothing a tmux kill does ends it: only a
    /// signal sent to its own pid does.
    IgnoresHangupAndNeverReadsItsPane,
    /// Ignores SIGHUP and SIGTERM too, and never reads its pane: only SIGKILL ends it, so whatever
    /// ends it waits out its whole grace first.
    IgnoresHangupAndTerminationAndNeverReadsItsPane,
    /// Writes the named file into its working directory (the session's worktree) when it is hung
    /// up or terminated, then exits — an agent that saves its work as it is ended.
    LeavesAFileWhenEnded(&'static str),
}

/// What a suite installs on the host before it is served; [`nothing_more`] for one that installs
/// nothing.
pub type HostInstall = fn(DaemonSessionHost) -> DaemonSessionHost;

fn nothing_more(host: DaemonSessionHost) -> DaemonSessionHost {
    host
}

/// [`a_daemon_with_a_private_tmux`] with `install` applied to its host.
pub async fn a_daemon_with_a_private_tmux_installing(install: HostInstall) -> TmuxAgentDaemon {
    a_daemon_of(AgentTemperament::HoldsItsPane, None, install).await
}

pub async fn a_daemon_whose_agent(temperament: AgentTemperament) -> TmuxAgentDaemon {
    a_daemon_of(temperament, None, nothing_more).await
}

/// [`a_daemon_whose_agent`] with `install` applied to its host.
pub async fn a_daemon_whose_agent_installing(
    temperament: AgentTemperament,
    install: HostInstall,
) -> TmuxAgentDaemon {
    a_daemon_of(temperament, None, install).await
}

/// A daemon in a common room whose one peer is `peer`.
pub async fn a_daemon_in_a_room_with(peer: Arc<scripted_peer::ScriptedPeer>) -> TmuxAgentDaemon {
    a_daemon_of(AgentTemperament::HoldsItsPane, Some(peer), nothing_more).await
}

/// [`a_daemon_in_a_room_with`] with `install` applied to its host.
pub async fn a_daemon_in_a_room_installing(
    peer: Arc<scripted_peer::ScriptedPeer>,
    install: HostInstall,
) -> TmuxAgentDaemon {
    a_daemon_of(AgentTemperament::HoldsItsPane, Some(peer), install).await
}

async fn a_daemon_of(
    temperament: AgentTemperament,
    common_room: Option<Arc<scripted_peer::ScriptedPeer>>,
    install: HostInstall,
) -> TmuxAgentDaemon {
    let tmux = PrivateTmux::started();
    let sessions_dir = tempfile::tempdir().unwrap();
    let stub_dir = tempfile::tempdir().unwrap();
    let launches = stub_dir.path().join("launches.log");
    let environment = stub_dir.path().join("environment.txt");
    let working_directory = stub_dir.path().join("cwd.txt");
    let mut stub = a_stub_agent_script(stub_dir.path(), "stub_claude.sh");
    // An ignored signal stays ignored across `exec`, so what the stub ends in ignores it too.
    match temperament {
        AgentTemperament::HoldsItsPane => {}
        AgentTemperament::IgnoresHangupAndNeverReadsItsPane => {
            stub = stub.with_prelude("trap '' HUP");
        }
        AgentTemperament::IgnoresHangupAndTerminationAndNeverReadsItsPane => {
            stub = stub.with_prelude("trap '' HUP TERM");
        }
        AgentTemperament::LeavesAFileWhenEnded(file) => {
            stub = stub.with_prelude(&format!(
                "trap 'echo \"written as it ended\" > {file}; exit 0' HUP TERM"
            ));
        }
    }
    let stub = stub
        .with_prelude(&format!("pwd -P > \"{}\"", working_directory.display()))
        .recording_env_to(&environment, &["CLAUDE_CODE_NO_FLICKER"])
        .appending_argv_to(&launches);
    let stub = match temperament {
        // A trap runs once the foreground command returns: `wait` returns at once on a signal,
        // where a foreground `sleep` would hold the trap until it finished.
        AgentTemperament::LeavesAFileWhenEnded(_) => stub.then_running("sleep 120 & wait $!"),
        AgentTemperament::IgnoresHangupAndNeverReadsItsPane
        | AgentTemperament::IgnoresHangupAndTerminationAndNeverReadsItsPane => {
            // The pane's terminal stays its stdin/stdout/stderr: a process that closed every slave
            // end would make tmux see its pty close on Linux and destroy the session at once,
            // before the test has a session to delete.
            stub.then_running("exec sleep 120")
        }
        AgentTemperament::HoldsItsPane => stub.then_reading_stdin(),
    }
    .build();
    let repo = a_registered_project(sessions_dir.path());
    let (config_dir, config) = a_config_running(&stub);
    let manager = Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs()));
    let host = a_session_host_in(
        config,
        sessions_dir.path().to_path_buf(),
        Arc::clone(&manager),
        common_room.map(|peer| peer as Arc<dyn tddy_daemon_extensions::PeerForwarder>),
        install,
    );
    TmuxAgentDaemon {
        host,
        manager,
        sessions_base: sessions_dir.path().to_path_buf(),
        launches,
        environment,
        working_directory,
        tmux,
        _dirs: vec![sessions_dir, stub_dir, config_dir],
        _repo: repo,
    }
}

/// A daemon config, and the coding agents the host installs: `claude` and `warp` are the stub.
type AConfigAndItsAgents = (
    DaemonConfig,
    Arc<tddy_agent_launch::spec_launch::HostCodingAgents>,
);

fn a_config_running(stub_agent: &Path) -> (tempfile::TempDir, AConfigAndItsAgents) {
    let dir = tempfile::tempdir().unwrap();
    let user = this_os_user();
    let yaml = "allowed_tools:\n  - path: /bin/true\n    label: true\n";
    let path = dir.path().join("daemon.yaml");
    std::fs::write(&path, yaml).unwrap();
    std::fs::write(
        std::path::Path::new(&(path))
            .parent()
            .expect("a config directory")
            .join("users.yaml"),
        format!("- github_user: \"{user}\"\n  os_user: \"{user}\"\n"),
    )
    .unwrap();
    let config = DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).expect("config must parse");
    let agents = tddy_session_lifecycle::test_util::coding_agents_with_binaries(
        &tddy_fs_testing::disk_fs(),
        tddy_actions_testing::a_tool_host_with_envs_on(tddy_fs_testing::disk_fs()),
        &[("claude", stub_agent), ("warp", stub_agent)],
    );
    (dir, (config, agents))
}

pub fn a_session_host(
    config_and_agents: AConfigAndItsAgents,
    sessions_base: PathBuf,
    manager: Arc<CliSessionManager>,
) -> Arc<DaemonSessionHost> {
    a_session_host_in(
        config_and_agents,
        sessions_base,
        manager,
        None,
        nothing_more,
    )
}

/// [`a_session_host`], in a common room forwarding through `common_room` when there is one.
fn a_session_host_in(
    (config, agents): AConfigAndItsAgents,
    sessions_base: PathBuf,
    manager: Arc<CliSessionManager>,
    common_room: Option<Arc<dyn tddy_daemon_extensions::PeerForwarder>>,
    install: HostInstall,
) -> Arc<DaemonSessionHost> {
    let data_dir = sessions_base.clone();
    let sessions_base_resolver: SessionsBaseResolver =
        Arc::new(move |_| Some(sessions_base.clone()));
    let user = this_os_user();
    let user_resolver: UserResolver =
        Arc::new(move |token| (token == VALID_TOKEN).then(|| user.clone()));
    let host = Arc::new(install(
        DaemonSessionHost::new(
            tddy_fs_testing::disk_fs(),
            config.clone(),
            sessions_base_resolver,
            data_dir,
            user_resolver,
            None,
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
            tddy_session_lifecycle::peer_routing::PeerRouting::new(
                config.clone(),
                Arc::new(
                    tddy_host_service_api::api::multi_host::LocalOnlyEligibleDaemonSource::for_config(
                        &config,
                    ),
                ),
                common_room.map(|forwarder| {
                    tddy_daemon_kernel::peer_forwarding::CommonRoom::new(forwarder, &config)
                }),
            ),
            Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
            manager,
            agents,
            tddy_session_lifecycle_testing::a_host_assembly(),
        )
        .with_session_files(std::sync::Arc::new(
            tddy_session_lifecycle::test_util::NoContextDocuments,
        ))
        .with_harness_profiles(std::sync::Arc::new(
            tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
        ))
        .with_host_git(suite_host_git()),
    ));
    host.install_sandbox_rpc_bridge();
    host
}

include!("../host_git/fixture.rs");

/// A git repo with an `origin`, registered as the test project under `sessions_base/projects`.
fn a_registered_project(sessions_base: &Path) -> tempfile::TempDir {
    let repo_dir = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        tddy_workspace_bins::git_stub::command()
            .args(args)
            .current_dir(repo_dir.path())
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "t@t.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "t@t.com")
            .output()
            .expect("git command failed");
    };
    run(&["init", "-b", "main"]);
    run(&["commit", "--allow-empty", "-m", "init"]);
    run(&["remote", "add", "origin", repo_dir.path().to_str().unwrap()]);
    run(&["push", "-u", "origin", "main"]);
    let projects_dir = sessions_base.join("projects");
    std::fs::create_dir_all(&projects_dir).unwrap();
    std::fs::write(
        projects_dir.join("projects.yaml"),
        format!(
            "projects:\n  - project_id: {TEST_PROJECT_ID}\n    name: {TEST_PROJECT_ID}\n    git_url: \"\"\n    main_repo_path: {}\n",
            repo_dir.path().display()
        ),
    )
    .unwrap();
    repo_dir
}

pub fn a_claude_cli_start_request(run_in_tmux: bool, sandbox: bool) -> StartSessionRequest {
    StartSessionRequest {
        session_token: VALID_TOKEN.to_string(),
        project_id: TEST_PROJECT_ID.to_string(),
        session_type: "claude-cli".to_string(),
        model: TEST_MODEL.to_string(),
        run_in_tmux: Some(run_in_tmux),
        sandbox,
        ..Default::default()
    }
}

impl TmuxAgentDaemon {
    pub async fn starts_a_session_in_tmux(&self) -> String {
        self.host
            .start_session(Request::direct(a_claude_cli_start_request(true, false)))
            .await
            .expect("StartSession with run_in_tmux must succeed")
            .into_inner()
            .session_id
    }

    /// A tmux-run session whose agent is running in its tmux session: its id and that tmux session.
    pub async fn a_running_tmux_session(&self) -> (String, String) {
        let session_id = self.starts_a_session_in_tmux().await;
        let name = self.tmux_session_of(&session_id);
        self.until_the_agent_ran_in_tmux_session(&self.tmux, &name)
            .await;
        (session_id, name)
    }

    /// [`Self::a_running_tmux_session`] of the Warp harness, whose pane is kept after its agent exits.
    pub async fn a_running_warp_tmux_session(&self) -> (String, String) {
        let request = StartSessionRequest {
            session_type: "warp-cli".to_string(),
            model: String::new(),
            ..a_claude_cli_start_request(true, false)
        };
        let session_id = self
            .host
            .start_session(Request::direct(request))
            .await
            .expect("StartSession of a warp session with run_in_tmux must succeed")
            .into_inner()
            .session_id;
        let name = self.tmux_session_of(&session_id);
        self.until_the_agent_ran_in_tmux_session(&self.tmux, &name)
            .await;
        (session_id, name)
    }

    /// A tmux-run session whose agent runs in `worktree` — a checkout the daemon did not cut for
    /// it: the start was handed it as its `repo_path`, the way a session started on another
    /// session's worktree or on a project's home worktree runs. Answers its id and tmux session.
    pub async fn a_running_tmux_session_in(&self, worktree: &Path) -> (String, String) {
        let request = StartSessionRequest {
            repo_path: worktree.to_string_lossy().into_owned(),
            ..a_claude_cli_start_request(true, false)
        };
        let session_id = self
            .host
            .start_session(Request::direct(request))
            .await
            .expect("StartSession with a client-supplied repo_path must succeed")
            .into_inner()
            .session_id;
        let name = self.tmux_session_of(&session_id);
        self.until_the_agent_ran_in_tmux_session(&self.tmux, &name)
            .await;
        (session_id, name)
    }

    /// The registered project's primary checkout — its `main_repo_path`, on `main`.
    pub fn primary_checkout(&self) -> &Path {
        self._repo.path()
    }

    pub async fn deletes(&self, session_id: &str) {
        self.host
            .delete_session(Request::direct(DeleteSessionRequest {
                session_token: VALID_TOKEN.to_string(),
                session_id: session_id.to_string(),
            }))
            .await
            .expect("DeleteSession");
    }

    pub fn session_dir(&self, session_id: &str) -> PathBuf {
        self.sessions_base.join("sessions").join(session_id)
    }

    pub fn metadata_of(&self, session_id: &str) -> tddy_core::SessionMetadata {
        tddy_core::read_session_metadata_on(&tddy_fs_testing::DiskFs, &self.session_dir(session_id))
            .expect("the session's .session.yaml is readable")
    }

    /// The pid the session recorded for its agent.
    pub fn agent_pid_of(&self, session_id: &str) -> u32 {
        self.metadata_of(session_id)
            .pid
            .expect("a tmux-run session records its agent's pid")
    }

    /// The tmux node of `session_id`'s main in its tab roster (`tabs.yaml`).
    fn with_tmux_main_node<T>(
        &self,
        session_id: &str,
        change: impl FnOnce(&mut tddy_core::tab_roster::LaunchNode) -> T,
    ) -> T {
        let dir = self.session_dir(session_id);
        let mut roster = tddy_core::tab_roster::read_tab_roster_on(&tddy_fs_testing::DiskFs, &dir)
            .expect("the session's tabs.yaml reads");
        let node = roster
            .tabs
            .iter_mut()
            .find(|tab| tab.terminal_id == "main")
            .and_then(|main| {
                main.launch
                    .iter_mut()
                    .find(|node| node.kind == tddy_core::tab_roster::TMUX_KIND)
            })
            .expect("a tmux-run session's roster records its main's tmux node");
        let answer = change(node);
        tddy_core::tab_roster::write_tab_roster_on(&tddy_fs_testing::DiskFs, &dir, &roster)
            .expect("tabs.yaml is rewritten");
        answer
    }

    /// When the session's roster says its agent started: the tmux main node's start.
    pub fn recorded_agent_start(&self, session_id: &str) -> Option<ProcessStart> {
        self.with_tmux_main_node(session_id, |node| {
            node.property(tddy_core::tab_roster::START_PROPERTY)
                .map(|secs| ProcessStart::from_epoch_secs(secs.parse().expect("whole seconds")))
        })
    }

    /// Rewrite the start the session's roster recorded for its agent to `start`.
    pub fn records_the_agent_start(&self, session_id: &str, start: ProcessStart) {
        self.with_tmux_main_node(session_id, |node| {
            node.properties.insert(
                tddy_core::tab_roster::START_PROPERTY.to_string(),
                start.epoch_secs().to_string(),
            );
        });
    }

    /// The tmux session the daemon recorded for `session_id`, once it has recorded one.
    pub fn tmux_session_of(&self, session_id: &str) -> String {
        self.metadata_of(session_id)
            .tmux_session
            .expect("a tmux-run session records its tmux session")
    }

    /// The worktree the session's agent was cut into.
    pub fn worktree_of(&self, session_id: &str) -> PathBuf {
        PathBuf::from(
            self.metadata_of(session_id)
                .repo_path
                .expect("the session records its worktree"),
        )
        .canonicalize()
        .unwrap()
    }

    pub async fn until_the_agent_ran_in_tmux_session(&self, tmux: &PrivateTmux, name: &str) {
        eventually(
            "the stub agent to be launched in its tmux session",
            OBSERVE,
            || {
                read_last_appended_argv(&self.launches)?;
                tmux.has_session(name)
                    .then_some(())
                    .ok_or_else(|| format!("tmux has no session {name:?} yet"))
            },
        )
        .await;
    }
}

/// Whether `pid` names a running process. A zombie is not one.
pub fn a_process_is_alive(pid: u32) -> bool {
    tddy_cli_sessions::process_start::live_process_start(pid).is_some()
}

/// Kills `pid` when dropped — so an agent a test expects to survive does not outlive the test,
/// whether its assertions pass or not.
pub struct KilledOnDrop(pub u32);

impl Drop for KilledOnDrop {
    fn drop(&mut self) {
        unsafe {
            libc::kill(self.0 as i32, libc::SIGKILL);
        }
    }
}
