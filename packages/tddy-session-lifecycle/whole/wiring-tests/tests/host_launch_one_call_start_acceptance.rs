//! Acceptance: a host's launch script, installed through a project-home session, is what a child
//! session's start on that host runs — the one-call start (`#host-launch` 3/5) engages for every
//! session started on the host, not only for the session that cached the script.
//!
//! The home session caches and installs the script through the real [`HostRoster`] — the calls
//! behind `PutHostLaunchScript` and `InstallHostLaunchScripts` — on a stand-in ssh machine. A
//! child session is then started on that machine through the real [`DaemonSessionHost`]. The
//! script records each run and the manifest it was framed; the stub agent records each run the
//! many-call path would make in the child's worktree.
//!
//! Regression: the gate read the launch script from the starting session's own directory, where
//! nothing was ever cached, so every start ran the many-call path — 28 remote calls on a Coder
//! workspace whose script was installed and probed (2026-12-20, remote-big).
//!
//! PRD: docs/ft/daemon/changelog/2026-12-13-host-launch-one-call-start.md

#[path = "../../../tests/agent_registry_support/mod.rs"]
mod agent_registry_support;
#[allow(dead_code)] // the resume and liveness checks are the target-session suites'
#[path = "../../../tests/agent_run_support/mod.rs"]
mod agent_run_support;
#[path = "../../../tests/cli_harness_support/mod.rs"]
mod cli_harness_support;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_host_roster::{
    AutoHost, DiskProbe, DiskProbeFailure, HostDescription, HostDirectory, HostRoster,
    HostRosterDeps, HostRosterStore, RosterClock, RosterSessionSource, ShellForHost,
};
use tddy_host_roster_api::api::roster_values::{HostDisk, RosterError, RosterHostKind};
use tddy_host_service::host_lifecycle::{HostLifecycle, HostLifecycleError, HostLifecycleResolver};
use tddy_host_service::host_roster_port::RosterCaller;
use tddy_remote_shell::{RemoteShell, SshShell};
use tddy_rpc::Request;
use tddy_service::proto::session::start_session_event::Event as StartEvent;
use tddy_service::proto::session::{
    session_target, SessionService as SessionServiceTrait, SessionTarget, SshTarget,
    StartSessionRequest,
};
use tddy_session_lifecycle::claude_cli_session::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_testing_commons::remote_target::{write_executable, StandInSshTarget};

use agent_registry_support::builtin_yaml_as;
use agent_run_support::read_agent_runs;
use cli_harness_support::{
    a_daemon_config, create_test_repo_with_origin, current_os_user, register_project, session_host,
    VALID_TOKEN,
};

const TEST_PROJECT_ID: &str = "one-call-project";
const AGENT_ID: &str = "acme";
const SESSION_TYPE: &str = "acme-cli";
const MODEL: &str = "acme-1";
const BRANCH: &str = "acme-work";
/// The ssh `Host` alias the machine is known by.
const TARGET_ALIAS: &str = "buildbox";
/// This daemon's routing id, the first segment of every host id its rosters derive.
const THIS_DAEMON: &str = "this-daemon";
/// The project-home session that caches and installs the host's launch script.
const HOME_SESSION: &str = "home-1";

/// The host id the home session's roster lists the machine under.
fn the_host_id() -> String {
    format!("{THIS_DAEMON}/ssh/{TARGET_ALIAS}")
}

/// A stub agent: appends one line per run — its pid, its working directory and its arguments — to
/// `runs`, prints a banner, then stays up until it is hung up.
fn a_stub_agent(runs: &Path) -> String {
    format!(
        r#"#!/bin/sh
{{ printf '%s\t%s' "$$" "$(/bin/pwd -P)"; for arg in "$@"; do printf '\t%s' "$arg"; done; printf '\n'; }} >> '{runs}'
printf 'ACME UP\n'
while :; do /bin/sleep 0.1; done
"#,
        runs = runs.display()
    )
}

/// The host's tailored start script: `--probe` answers; a start reads the framed manifest off its
/// stdin up to the end marker, keeps it, appends its mode to `~/one-call-runs`, starts a stand-in
/// agent that lives as long as the machine's directory does, and prints the result line.
const A_START_SCRIPT: &str = r#"#!/bin/sh
if [ "$1" = --probe ]; then echo 'probe ok: sh'; exit 0; fi
: > "$HOME/one-call-frame"
while IFS= read -r line; do
  printf '%s\n' "$line" >> "$HOME/one-call-frame"
  [ "$line" = TDDY-MANIFEST-END ] && break
done
printf '%s\n' "${1:-start}" >> "$HOME/one-call-runs"
( while [ -d "$HOME/opt" ]; do /bin/sleep 0.2; done ) </dev/null >/dev/null 2>&1 &
printf '{"tmux_session":"tddy-one-call","agent_pid":%s}\n' "$!"
"#;

/// A daemon with one registered project and the `acme` agent installed on its host and on the
/// machine behind [`TARGET_ALIAS`], with a project-home session whose roster lists that machine.
struct ADaemonWithAHomeAndATarget {
    service: Arc<DaemonSessionHost>,
    roster: HostRoster,
    runs: PathBuf,
    target: StandInSshTarget,
    _repo_dir: tempfile::TempDir,
    _sessions_dir: tempfile::TempDir,
    _stub_dir: tempfile::TempDir,
}

fn a_daemon_with_a_home_and_a_target() -> ADaemonWithAHomeAndATarget {
    let repo_dir = tempfile::tempdir().unwrap();
    create_test_repo_with_origin(repo_dir.path());
    let sessions_dir = tempfile::tempdir().unwrap();
    let sessions_base = std::fs::canonicalize(sessions_dir.path()).unwrap();
    register_project(
        &sessions_base.join("projects"),
        repo_dir.path(),
        TEST_PROJECT_ID,
    );
    let tools = sessions_base.join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    std::fs::write(tools.join("acme.yaml"), builtin_yaml_as("claude", AGENT_ID)).unwrap();
    // The home session exists as the daemon holds it: a directory under the sessions base.
    std::fs::create_dir_all(sessions_base.join("sessions").join(HOME_SESSION)).unwrap();

    let stub_dir = tempfile::tempdir().unwrap();
    let stub_bin = std::fs::canonicalize(stub_dir.path()).unwrap();
    let runs = stub_bin.join("runs");
    let stub = stub_bin.join(AGENT_ID);
    write_executable(&stub, &a_stub_agent(&runs));

    let manager = Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs()));
    // As the daemon runtime does: a start on the machine reads the launch scripts cached here.
    let service = Arc::new(
        session_host(
            a_daemon_config(),
            SESSION_TYPE,
            &stub,
            sessions_base.clone(),
            Arc::clone(&manager),
        )
        .with_launch_scripts(Arc::new(tddy_host_roster::LaunchScriptStore::new(
            Arc::new(tddy_fs_testing::DiskFs),
        )))
        .with_key_settler(Arc::new(tddy_ssh_key::SshKeyLoader)),
    );
    service.install_sandbox_rpc_bridge();
    let target = StandInSshTarget::behind_ssh();
    write_executable(&target.agents_dir().join(AGENT_ID), &a_stub_agent(&runs));

    let roster = HostRoster::new(HostRosterDeps {
        sessions_base_of: {
            let base = sessions_base.clone();
            Arc::new(move |_os_user: &str| Some(base.clone()))
        },
        fs: Arc::new(tddy_fs_testing::DiskFs),
        store: HostRosterStore::new(Arc::new(tddy_fs_testing::DiskFs)),
        launch_scripts: tddy_host_roster::LaunchScriptStore::new(Arc::new(tddy_fs_testing::DiskFs)),
        sessions: Arc::new(TheHomeSessionListsTheMachine),
        directory: Arc::new(NoDirectory),
        lifecycles: Arc::new(NoLifecycles),
        tasks: Arc::new(tddy_task_contract::MemTasks::new()),
        disk: Arc::new(NoDisk),
        shells: Arc::new(TheMachineOverSsh),
        clock: Arc::new(TheWallClock),
        local_daemon_instance_id: THIS_DAEMON.to_string(),
    });
    ADaemonWithAHomeAndATarget {
        service,
        roster,
        runs,
        target,
        _repo_dir: repo_dir,
        _sessions_dir: sessions_dir,
        _stub_dir: stub_dir,
    }
}

impl ADaemonWithAHomeAndATarget {
    /// The home session's owner, as the roster's RPCs and tools name their caller.
    fn the_owner() -> RosterCaller {
        RosterCaller {
            subject: "the-owner".to_string(),
            os_user: current_os_user(),
        }
    }

    /// The home session caches [`A_START_SCRIPT`] for the machine and installs it there — what
    /// `PutHostLaunchScript` then `InstallHostLaunchScripts` do.
    async fn the_home_session_installs_the_start_script(&self) {
        self.roster
            .put_launch_script(
                &Self::the_owner(),
                HOME_SESSION,
                &the_host_id(),
                tddy_host_roster_scripts::START_SCRIPT_NAME,
                A_START_SCRIPT,
            )
            .await
            .expect("the home session caches the start script");
        let (_installed, probe) = self
            .roster
            .install_launch_scripts(&Self::the_owner(), HOME_SESSION, &the_host_id())
            .await
            .expect("the home session installs the start script on the machine");
        assert_eq!(probe.trim(), "probe ok: sh");
    }

    /// A start of an `acme-cli` session whose agent runs on the machine, outside tmux.
    async fn a_child_session_on_the_target(&self) -> String {
        self.service
            .start_session(Request::direct(StartSessionRequest {
                session_token: VALID_TOKEN.to_string(),
                project_id: TEST_PROJECT_ID.to_string(),
                session_type: SESSION_TYPE.to_string(),
                model: MODEL.to_string(),
                branch_worktree_intent: "new_branch_from_base".to_string(),
                new_branch_name: BRANCH.to_string(),
                target: Some(SessionTarget {
                    kind: Some(session_target::Kind::Ssh(SshTarget {
                        config_host: TARGET_ALIAS.to_string(),
                    })),
                }),
                run_in_tmux: Some(false),
                ..Default::default()
            }))
            .await
            .map(|started| started.into_inner().session_id)
            .expect("a start on a host with an installed launch script succeeds")
    }

    /// [`Self::a_child_session_on_the_target`], streamed: every event its start sent, until it
    /// ended.
    async fn a_streamed_child_session_on_the_target(&self) -> Vec<StartEvent> {
        use futures_util::StreamExt;
        let mut stream = self
            .service
            .stream_start_session(Request::direct(StartSessionRequest {
                session_token: VALID_TOKEN.to_string(),
                project_id: TEST_PROJECT_ID.to_string(),
                session_type: SESSION_TYPE.to_string(),
                model: MODEL.to_string(),
                branch_worktree_intent: "new_branch_from_base".to_string(),
                new_branch_name: BRANCH.to_string(),
                target: Some(SessionTarget {
                    kind: Some(session_target::Kind::Ssh(SshTarget {
                        config_host: TARGET_ALIAS.to_string(),
                    })),
                }),
                run_in_tmux: Some(false),
                ..Default::default()
            }))
            .await
            .expect("StreamStartSession accepts the request")
            .into_inner();
        let mut events = Vec::new();
        while let Some(item) = tokio::time::timeout(A_START_ENDS_WITHIN, stream.next())
            .await
            .expect("the start's stream ends within its bound")
        {
            let event = item.expect("a start on a host with an installed launch script succeeds");
            events.extend(event.event);
        }
        events
    }

    /// Each run of the installed start script on the machine, by its mode.
    fn the_start_script_runs(&self) -> Vec<String> {
        std::fs::read_to_string(self.target.root.join("one-call-runs"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// The session id of the manifest the start script was last framed; `None` when it never ran.
    fn the_framed_session_id(&self) -> Option<String> {
        let frame = std::fs::read(self.target.root.join("one-call-frame")).ok()?;
        let manifest = tddy_agent_launch::launch_manifest::unframe_manifest(&frame)
            .expect("the frame is a launch manifest");
        Some(manifest.session_id)
    }

    /// The stub agent's runs in `session_id`'s worktree on the machine: the many-call path starts
    /// the agent there itself.
    fn many_call_runs_of(&self, session_id: &str) -> usize {
        let worktree = self.target.worktree_of(session_id);
        read_agent_runs(&self.runs)
            .iter()
            .filter(|run| run.cwd == worktree)
            .count()
    }
}

#[tokio::test]
#[serial_test::serial]
async fn a_child_session_on_a_host_whose_script_a_home_session_installed_starts_in_one_call() {
    // Given a project-home session that cached and installed the machine's start script
    let daemon = a_daemon_with_a_home_and_a_target();
    daemon.the_home_session_installs_the_start_script().await;

    // When another session of the project is started on that machine
    let child = daemon.a_child_session_on_the_target().await;

    // Then its start ran the installed script once, framed with the child's manifest, and the
    // many-call path never started the agent in the child's worktree
    assert_eq!(
        (
            daemon.the_start_script_runs(),
            daemon.the_framed_session_id(),
            daemon.many_call_runs_of(&child),
        ),
        (vec!["start".to_string()], Some(child.clone()), 0)
    );
}

/// How long a streamed start may take, end to end, before the test gives up on it.
const A_START_ENDS_WITHIN: std::time::Duration = std::time::Duration::from_secs(120);

/// The calls a start told it began, by id, and how each that ended ended.
fn the_calls_it_told(events: &[StartEvent]) -> Vec<(String, Option<(i32, i32)>)> {
    use tddy_service::proto::session::start_remote_call_activity::Activity;
    events
        .iter()
        .filter_map(|event| match event {
            StartEvent::RemoteCallActivity(activity) => match &activity.activity {
                Some(Activity::Started(started)) => {
                    Some((activity.call_id, started.command.clone()))
                }
                _ => None,
            },
            _ => None,
        })
        .map(|(call_id, command)| {
            let ended = events.iter().find_map(|event| match event {
                StartEvent::RemoteCall(call) if call.call_id == call_id => {
                    Some((call.outcome, call.exit_code))
                }
                _ => None,
            });
            (command, ended)
        })
        .collect()
}

#[tokio::test]
#[serial_test::serial]
async fn a_one_call_starts_launch_call_is_told_started_and_ended_with_the_scripts_exit() {
    // Given a project-home session that cached and installed the machine's start script
    let daemon = a_daemon_with_a_home_and_a_target();
    daemon.the_home_session_installs_the_start_script().await;

    // When another session of the project is started on that machine, streaming its progress
    let events = daemon.a_streamed_child_session_on_the_target().await;

    // Then the one call through the installed script is one of the calls the start told: begun,
    // then ended — the script returns once the agent runs — exited 0
    let script = tddy_agent_launch::launch_manifest::start_script_command();
    assert_eq!(
        the_calls_it_told(&events)
            .into_iter()
            .filter(|(command, _)| command.starts_with(&script))
            .map(|(_, ended)| ended)
            .collect::<Vec<_>>(),
        vec![Some((
            tddy_service::proto::session::start_remote_call::Outcome::Exited as i32,
            0
        ))]
    );
}

/// The home session's roster lists the machine automatically, as a host its sessions ran on.
struct TheHomeSessionListsTheMachine;

#[async_trait]
impl RosterSessionSource for TheHomeSessionListsTheMachine {
    async fn auto_hosts(
        &self,
        _sessions_base: &Path,
        session_id: &str,
    ) -> Result<Vec<AutoHost>, RosterError> {
        Ok(if session_id == HOME_SESSION {
            vec![AutoHost {
                host_id: the_host_id(),
                label: TARGET_ALIAS.to_string(),
                kind: RosterHostKind::Ssh,
                via_session: HOME_SESSION.to_string(),
            }]
        } else {
            Vec::new()
        })
    }
}

/// The machine, reached through the stand-in `ssh` first on this process's `PATH`.
struct TheMachineOverSsh;

#[async_trait]
impl ShellForHost for TheMachineOverSsh {
    async fn shell_for(
        &self,
        _subject: &str,
        host_id: &str,
    ) -> Result<Arc<dyn RemoteShell>, String> {
        if host_id == the_host_id() {
            Ok(Arc::new(SshShell::new(TARGET_ALIAS)))
        } else {
            Err(format!("no shell for {host_id}"))
        }
    }
}

/// Nothing is added by hand in this suite, so nothing is ever described.
struct NoDirectory;

#[async_trait]
impl HostDirectory for NoDirectory {
    async fn describe(
        &self,
        _subject: &str,
        host_id: &str,
    ) -> Result<HostDescription, RosterError> {
        Err(RosterError::UnknownHost(host_id.to_string()))
    }
}

/// No lifecycle is driven in this suite.
struct NoLifecycles;

#[async_trait]
impl HostLifecycleResolver for NoLifecycles {
    async fn resolve(
        &self,
        _subject: &str,
        host_id: &str,
    ) -> Result<Arc<dyn HostLifecycle>, HostLifecycleError> {
        Err(HostLifecycleError::Unreachable(format!(
            "no lifecycle for {host_id} in this suite"
        )))
    }
}

/// No disk is measured in this suite.
struct NoDisk;

#[async_trait]
impl DiskProbe for NoDisk {
    async fn free_disk(
        &self,
        _subject: &str,
        host_id: &str,
        _kind: RosterHostKind,
    ) -> Result<HostDisk, DiskProbeFailure> {
        Err(DiskProbeFailure::Unreachable(format!(
            "no disk for {host_id} in this suite"
        )))
    }
}

struct TheWallClock;

impl RosterClock for TheWallClock {
    fn now_unix_ms(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis() as u64)
            .unwrap_or(0)
    }
}
