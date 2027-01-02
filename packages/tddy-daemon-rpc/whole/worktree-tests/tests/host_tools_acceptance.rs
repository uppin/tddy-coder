//! The host tools over a real hosts roster (fakes behind it) and a fake lifecycle resolver:
//! listing with state, schedule, operations and disk; adding and removing; starting a Coder host
//! (its task read back with `ReadTaskOutput`); refusals for SSH and VM hosts and for hosts off the
//! caller's roster; extending a shutdown.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-tools.md

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use serde_json::{json, Value};
use tddy_daemon_rpc::exec_tool::host_tools::DaemonHostTools;
use tddy_daemon_rpc::exec_tool::task_tools::{DaemonTaskTools, RosterHostIds, SessionTaskScope};
use tddy_host_roster::{
    AutoHost, DiskProbe, DiskProbeFailure, HostDescription, HostDirectory, HostRoster,
    HostRosterDeps, HostRosterStore, RosterClock, RosterSessionSource, ShellForHost,
};
use tddy_host_roster_api::api::roster_values::{HostDisk, RosterError, RosterHostKind};
use tddy_host_service::host_lifecycle::{
    HostLifecycle, HostLifecycleCapabilities, HostLifecycleError, HostLifecycleResolver,
    HostLifecycleState, HostPower, LifecycleOp, NoLifecycle, StartedTask, HOST_START_TASK_KIND,
};
use tddy_host_service::host_roster_port::RosterCaller;
use tddy_remote_shell_testing::{ExecOutput, InMemoryShell, RemoteShell};
use tddy_task_api::api::{
    Retention, TaskBody, TaskContext, TaskLabels, TaskSpec, TaskStatus, Tasks, LABEL_HOST,
};
use tddy_task_contract::MemTasks;
use tddy_task_handle::task_log::LogStream;
use tddy_tool_engine_contract::ToolOutcome;
use tddy_tool_engine_session_tools::host_tools::{
    execute_host_tool, ADD_HOST, GET_HOST_LAUNCH_SCRIPTS, GET_HOST_LAUNCH_SCRIPT_EXAMPLE,
    INSTALL_HOST_LAUNCH_SCRIPTS, LIST_HOSTS, PROBE_HOST_LAUNCH_SCRIPTS, PUT_HOST_LAUNCH_SCRIPT,
    REMOVE_HOST, SCHEDULE_HOST_SHUTDOWN, START_HOST,
};
use tddy_tool_engine_session_tools::task_tools::{execute_task_tool, READ_TASK_OUTPUT};
use tddy_worktree_service_rules::session_target::HomeCaller;

const SESSION: &str = "orchestrator-1";
const LAPTOP: &str = "laptop";
const DEVBOX: &str = "laptop/coder/coder-3f1c9a52@coder.example.com/ada/devbox";
const BUILD_BOX: &str = "laptop/ssh/build-box";
const VM: &str = "laptop/vm/ci-runner";
const GPU: &str = "laptop/ssh/gpu";
const T0: u64 = 1_796_400_000_000;
const DEADLINE: u64 = T0 + 2 * 60 * 60 * 1000;
const HOUR: u64 = 60 * 60 * 1000;
const GIB: u64 = 1024 * 1024 * 1024;

fn ada() -> RosterCaller {
    RosterCaller {
        subject: "ada-gh".to_string(),
        os_user: "ada".to_string(),
    }
}

fn the_orchestrator() -> HomeCaller {
    HomeCaller {
        session_id: SESSION.to_string(),
        project_id: "tddy-coder".to_string(),
    }
}

struct TheSessions;

#[async_trait]
impl RosterSessionSource for TheSessions {
    async fn auto_hosts(
        &self,
        _base: &std::path::Path,
        session_id: &str,
    ) -> Result<Vec<AutoHost>, RosterError> {
        let host = |host_id: &str, kind, via: &str| AutoHost {
            host_id: host_id.to_string(),
            label: host_id.rsplit('/').next().unwrap().to_string(),
            kind,
            via_session: via.to_string(),
        };
        Ok(if session_id == SESSION {
            vec![
                host(LAPTOP, RosterHostKind::Daemon, SESSION),
                host(DEVBOX, RosterHostKind::Coder, "child-a"),
                host(BUILD_BOX, RosterHostKind::Ssh, "child-b"),
                host(VM, RosterHostKind::Vm, "child-c"),
            ]
        } else {
            vec![]
        })
    }
}

struct TheDirectory;

#[async_trait]
impl HostDirectory for TheDirectory {
    async fn describe(
        &self,
        _subject: &str,
        host_id: &str,
    ) -> Result<HostDescription, RosterError> {
        match host_id {
            GPU => Ok(HostDescription {
                label: "gpu".to_string(),
                kind: RosterHostKind::Ssh,
            }),
            other => Err(RosterError::UnknownHost(other.to_string())),
        }
    }
}

/// Remote shells per host, scripted by the test through the shell it pulls out.
#[derive(Default)]
struct TheShells {
    shells: Mutex<BTreeMap<String, InMemoryShell>>,
}

impl TheShells {
    fn shell(&self, host_id: &str) -> InMemoryShell {
        self.shells
            .lock()
            .unwrap()
            .entry(host_id.to_string())
            .or_insert_with(|| InMemoryShell::new(host_id))
            .clone()
    }
}

#[async_trait]
impl ShellForHost for TheShells {
    async fn shell_for(
        &self,
        _subject: &str,
        host_id: &str,
    ) -> Result<Arc<dyn RemoteShell>, String> {
        Ok(Arc::new(self.shell(host_id)))
    }
}

struct FourHundredGibFree;

#[async_trait]
impl DiskProbe for FourHundredGibFree {
    async fn free_disk(
        &self,
        _s: &str,
        _h: &str,
        _k: RosterHostKind,
    ) -> Result<HostDisk, DiskProbeFailure> {
        Ok(HostDisk {
            free_bytes: 400 * GIB,
            total_bytes: 1000 * GIB,
            low: false,
            observed_unix_ms: T0,
        })
    }
}

struct AtT0;

impl RosterClock for AtT0 {
    fn now_unix_ms(&self) -> u64 {
        T0
    }
}

/// A start task that prints the CLI's last line and completes.
struct PrintsRunning;

#[async_trait]
impl TaskBody for PrintsRunning {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        ctx.log()
            .expect("a log")
            .append(LogStream::Stdout, "Workspace ada/devbox is running");
        TaskStatus::Completed { exit_code: Some(0) }
    }
}

/// The devbox: stopped or running, with a deadline that `extend_shutdown` moves.
struct TheDevbox {
    power: Mutex<HostPower>,
    deadline: AtomicU64,
}

#[async_trait]
impl HostLifecycle for TheDevbox {
    fn host_id(&self) -> &str {
        DEVBOX
    }

    fn capabilities(&self) -> HostLifecycleCapabilities {
        HostLifecycleCapabilities {
            set_shutdown: true,
            extend_shutdown: true,
            cancel_shutdown: true,
            ..HostLifecycleCapabilities::START_STOP
        }
    }

    async fn state(&self) -> Result<HostLifecycleState, HostLifecycleError> {
        Ok(HostLifecycleState {
            host_id: DEVBOX.to_string(),
            power: self.power.lock().unwrap().clone(),
            shutdown_at_unix_ms: Some(self.deadline.load(Ordering::SeqCst)),
            capabilities: self.capabilities(),
            observed_unix_ms: T0,
        })
    }

    async fn start(
        &self,
        tasks: &dyn Tasks,
        requested_by: &str,
    ) -> Result<StartedTask, HostLifecycleError> {
        let mut labels = TaskLabels::default();
        labels.0.insert(LABEL_HOST.to_string(), DEVBOX.to_string());
        let task = tasks
            .spawn_with(
                Box::new(PrintsRunning),
                TaskSpec {
                    kind: HOST_START_TASK_KIND.to_string(),
                    session_id: requested_by.to_string(),
                    labels,
                    retention: Retention::Kept,
                    with_log: true,
                    ..Default::default()
                },
            )
            .await;
        Ok(StartedTask {
            task_id: task.id.clone(),
            daemon_instance_id: LAPTOP.to_string(),
        })
    }

    async fn stop(&self, _tasks: &dyn Tasks, _by: &str) -> Result<StartedTask, HostLifecycleError> {
        unreachable!("not stopped in these tests")
    }

    async fn extend_shutdown(&self, by_ms: u64) -> Result<HostLifecycleState, HostLifecycleError> {
        self.deadline.fetch_add(by_ms, Ordering::SeqCst);
        self.state().await
    }
}

/// The VM: start/stop only.
struct TheVm;

#[async_trait]
impl HostLifecycle for TheVm {
    fn host_id(&self) -> &str {
        VM
    }

    fn capabilities(&self) -> HostLifecycleCapabilities {
        HostLifecycleCapabilities::START_STOP
    }

    async fn state(&self) -> Result<HostLifecycleState, HostLifecycleError> {
        Ok(HostLifecycleState {
            host_id: VM.to_string(),
            power: HostPower::Running,
            shutdown_at_unix_ms: None,
            capabilities: HostLifecycleCapabilities::START_STOP,
            observed_unix_ms: T0,
        })
    }

    async fn start(&self, _t: &dyn Tasks, _by: &str) -> Result<StartedTask, HostLifecycleError> {
        unreachable!("not started in these tests")
    }

    async fn stop(&self, _t: &dyn Tasks, _by: &str) -> Result<StartedTask, HostLifecycleError> {
        unreachable!("not stopped in these tests")
    }

    async fn extend_shutdown(&self, _by_ms: u64) -> Result<HostLifecycleState, HostLifecycleError> {
        Err(HostLifecycleError::Unsupported {
            op: LifecycleOp::ExtendShutdown,
            reason: "local VMs have no scheduled shutdown".to_string(),
        })
    }
}

struct TheLifecycles {
    devbox: Arc<TheDevbox>,
}

#[async_trait]
impl HostLifecycleResolver for TheLifecycles {
    async fn resolve(
        &self,
        _subject: &str,
        host_id: &str,
    ) -> Result<Arc<dyn HostLifecycle>, HostLifecycleError> {
        Ok(match host_id {
            DEVBOX => self.devbox.clone(),
            VM => Arc::new(TheVm),
            BUILD_BOX | GPU => Arc::new(NoLifecycle::new(host_id, "SSH hosts have no lifecycle")),
            other => Arc::new(NoLifecycle::new(
                other,
                "a tddy daemon host has no lifecycle",
            )),
        })
    }
}

struct RosterIdsOver(Arc<HostRoster>);

#[async_trait]
impl RosterHostIds for RosterIdsOver {
    async fn host_ids(&self, session_id: &str) -> Vec<String> {
        self.0
            .entries(&ada(), session_id)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|e| e.host_id)
            .collect()
    }
}

struct AWorld {
    base: tempfile::TempDir,
    roster: Arc<HostRoster>,
    devbox: Arc<TheDevbox>,
    shells: Arc<TheShells>,
    tasks: MemTasks,
}

fn a_world(devbox_power: HostPower) -> AWorld {
    let base = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(base.path().join("ada/sessions").join(SESSION)).expect("session dir");
    let tasks = MemTasks::new();
    let devbox = Arc::new(TheDevbox {
        power: Mutex::new(devbox_power),
        deadline: AtomicU64::new(DEADLINE),
    });
    let users_base: PathBuf = base.path().to_path_buf();
    let shells = Arc::new(TheShells::default());
    let roster = Arc::new(HostRoster::new(HostRosterDeps {
        sessions_base_of: Arc::new(move |os_user: &str| Some(users_base.join(os_user))),
        fs: Arc::new(tddy_fs_testing::DiskFs),
        store: HostRosterStore::new(Arc::new(tddy_fs_testing::DiskFs)),
        launch_scripts: tddy_host_roster::LaunchScriptStore::new(Arc::new(tddy_fs_testing::DiskFs)),
        sessions: Arc::new(TheSessions),
        directory: Arc::new(TheDirectory),
        lifecycles: Arc::new(TheLifecycles {
            devbox: devbox.clone(),
        }),
        tasks: Arc::new(tasks.clone()),
        disk: Arc::new(FourHundredGibFree),
        shells: Arc::clone(&shells) as Arc<dyn ShellForHost>,
        clock: Arc::new(AtT0),
        local_daemon_instance_id: LAPTOP.to_string(),
    }));
    AWorld {
        base,
        roster,
        devbox,
        shells,
        tasks,
    }
}

impl AWorld {
    fn tools(&self) -> DaemonHostTools {
        DaemonHostTools::new(
            self.roster.clone(),
            Arc::new(TheLifecycles {
                devbox: self.devbox.clone(),
            }),
            Arc::new(self.tasks.clone()),
            ada(),
        )
    }

    async fn call(&self, tool: &str, args: Value) -> ToolOutcome {
        execute_host_tool(&self.tools(), &the_orchestrator(), tool, &args.to_string()).await
    }
}

fn answer(outcome: &ToolOutcome) -> Value {
    assert!(
        !outcome.is_error,
        "the tool answered an error: {}",
        outcome.error_message
    );
    serde_json::from_str(&outcome.result_json).expect("a JSON answer")
}

fn host<'a>(listed: &'a Value, host_id: &str) -> &'a Value {
    listed["hosts"]
        .as_array()
        .expect("hosts")
        .iter()
        .find(|h| h["host_id"] == json!(host_id))
        .expect("listed")
}

#[tokio::test]
async fn list_hosts_answers_the_roster_with_state_schedule_operations_and_disk_per_host() {
    // Given
    let world = a_world(HostPower::Running);

    // When
    let listed = answer(&world.call(LIST_HOSTS, json!({})).await);

    // Then
    let devbox = host(&listed, DEVBOX);
    assert_eq!(devbox["kind"], json!("coder"));
    assert_eq!(devbox["power"], json!("running"));
    assert_eq!(devbox["shutdown_at_unix_ms"], json!(DEADLINE));
    assert_eq!(
        devbox["operations"],
        json!([
            "start",
            "stop",
            "set_shutdown",
            "extend_shutdown",
            "cancel_shutdown"
        ])
    );
    assert_eq!(devbox["disk"]["free_bytes"], json!(400 * GIB));
    assert_eq!(host(&listed, BUILD_BOX)["operations"], json!([]));
}

#[tokio::test]
async fn add_host_adds_a_known_host_and_refuses_an_unknown_id_naming_it() {
    // Given
    let world = a_world(HostPower::Running);

    // When
    let added = answer(&world.call(ADD_HOST, json!({ "host_id": GPU })).await);
    let refused = world
        .call(ADD_HOST, json!({ "host_id": "laptop/ssh/nowhere" }))
        .await;

    // Then
    assert_eq!(added["host_id"], json!(GPU));
    assert!(
        refused.is_error && refused.error_message.contains("laptop/ssh/nowhere"),
        "{}",
        refused.error_message
    );
}

#[tokio::test]
async fn remove_host_removes_an_automatic_entry_too() {
    // Given
    let world = a_world(HostPower::Running);

    // When
    let removed = answer(
        &world
            .call(REMOVE_HOST, json!({ "host_id": BUILD_BOX }))
            .await,
    );
    let listed = answer(&world.call(LIST_HOSTS, json!({})).await);

    // Then
    assert_eq!(removed["removed"], json!(true));
    assert!(listed["hosts"]
        .as_array()
        .unwrap()
        .iter()
        .all(|h| h["host_id"] != json!(BUILD_BOX)));
}

#[tokio::test]
async fn start_host_on_a_coder_host_answers_a_task_id_readable_with_read_task_output() {
    // Given — the devbox is stopped
    let world = a_world(HostPower::Stopped);

    // When
    let started = answer(&world.call(START_HOST, json!({ "host_id": DEVBOX })).await);
    let task_tools = DaemonTaskTools::new(
        Arc::new(world.tasks.clone()),
        Arc::new(SessionTaskScope::new(
            tddy_fs_testing::disk_fs(),
            world.base.path().join("ada"),
            Arc::new(RosterIdsOver(world.roster.clone())),
        )),
        LAPTOP,
    );
    let read = execute_task_tool(
        &task_tools,
        &the_orchestrator(),
        READ_TASK_OUTPUT,
        &json!({ "task_id": started["task_id"], "tail": 5 }).to_string(),
    )
    .await;

    // Then
    assert_eq!(started["daemon_instance_id"], json!(LAPTOP));
    let read = answer(&read);
    assert_eq!(
        read["lines"][0]["text"],
        json!("Workspace ada/devbox is running")
    );
}

#[tokio::test]
async fn start_host_on_an_ssh_host_is_refused_with_the_reason() {
    // Given
    let world = a_world(HostPower::Running);

    // When
    let refused = world
        .call(START_HOST, json!({ "host_id": BUILD_BOX }))
        .await;

    // Then
    assert!(refused.is_error);
    assert!(
        refused
            .error_message
            .contains("SSH hosts have no lifecycle"),
        "{}",
        refused.error_message
    );
}

#[tokio::test]
async fn schedule_host_shutdown_with_extend_by_answers_the_new_deadline() {
    // Given
    let world = a_world(HostPower::Running);

    // When
    let changed = answer(
        &world
            .call(
                SCHEDULE_HOST_SHUTDOWN,
                json!({ "host_id": DEVBOX, "extend_by_ms": HOUR }),
            )
            .await,
    );

    // Then
    assert_eq!(
        changed["state"]["shutdown_at_unix_ms"],
        json!(DEADLINE + HOUR)
    );
}

#[tokio::test]
async fn schedule_host_shutdown_on_a_vm_host_is_refused_with_the_reason() {
    // Given
    let world = a_world(HostPower::Running);

    // When
    let refused = world
        .call(
            SCHEDULE_HOST_SHUTDOWN,
            json!({ "host_id": VM, "extend_by_ms": HOUR }),
        )
        .await;

    // Then
    assert!(refused.is_error);
    assert!(
        refused
            .error_message
            .contains("local VMs have no scheduled shutdown"),
        "{}",
        refused.error_message
    );
}

#[tokio::test]
async fn put_then_get_launch_scripts_round_trips_the_body_with_its_hash() {
    // Given a host on the caller's roster with no scripts yet
    let world = a_world(HostPower::Running);
    let empty = answer(
        &world
            .call(GET_HOST_LAUNCH_SCRIPTS, json!({ "host_id": DEVBOX }))
            .await,
    );
    assert_eq!(empty["scripts"], json!([]));

    // When a script is put for it
    let stored = answer(
        &world
            .call(
                PUT_HOST_LAUNCH_SCRIPT,
                json!({ "host_id": DEVBOX, "name": "tddy-start-session", "body": "abc" }),
            )
            .await,
    );

    // Then the answer carries the known SHA-256 of "abc", and a get reads it back
    assert_eq!(
        stored["sha256"],
        json!("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
    let got = answer(
        &world
            .call(GET_HOST_LAUNCH_SCRIPTS, json!({ "host_id": DEVBOX }))
            .await,
    );
    assert_eq!(got["host_id"], json!(DEVBOX));
    assert_eq!(got["scripts"].as_array().expect("scripts").len(), 1);
    assert_eq!(got["scripts"][0]["body"], json!("abc"));
}

#[tokio::test]
async fn get_host_launch_script_example_answers_the_coder_example_for_a_coder_host() {
    // Given the devbox on the caller's roster
    let world = a_world(HostPower::Running);

    // When its example is asked for
    let example = answer(
        &world
            .call(GET_HOST_LAUNCH_SCRIPT_EXAMPLE, json!({ "host_id": DEVBOX }))
            .await,
    );

    // Then the Coder example comes back, a bash script answering --probe
    assert_eq!(example["kind"], json!("coder"));
    let body = example["body"].as_str().expect("a body");
    assert!(body.starts_with("#!/bin/bash"), "{body}");
    assert!(body.contains("--probe"), "{body}");
}

#[tokio::test]
async fn install_host_launch_scripts_answers_the_outcome_and_marks_the_scripts_installed() {
    // Given a cached script on the build box and a shell that installs and probes
    let world = a_world(HostPower::Running);
    answer(
        &world
            .call(
                PUT_HOST_LAUNCH_SCRIPT,
                json!({ "host_id": BUILD_BOX, "name": "tddy-start-session", "body": "abc" }),
            )
            .await,
    );
    world.shells.shell(BUILD_BOX).answers_when(|request| {
        if request.command.contains("--probe") {
            Some(ExecOutput::succeeded("probe ok: bash tmux git"))
        } else {
            Some(ExecOutput::succeeded(""))
        }
    });

    // When the install tool runs
    let outcome = answer(
        &world
            .call(INSTALL_HOST_LAUNCH_SCRIPTS, json!({ "host_id": BUILD_BOX }))
            .await,
    );

    // Then it answers the installed script and the probe's output, and a get reads
    // that exact body installed
    assert_eq!(outcome["probe_output"], json!("probe ok: bash tmux git"));
    assert_eq!(outcome["installed"].as_array().expect("installed").len(), 1);
    let got = answer(
        &world
            .call(GET_HOST_LAUNCH_SCRIPTS, json!({ "host_id": BUILD_BOX }))
            .await,
    );
    assert_eq!(got["scripts"][0]["installed"], json!(true));
    assert_eq!(
        got["scripts"][0]["installed_sha256"],
        got["scripts"][0]["sha256"]
    );
}

#[tokio::test]
async fn install_host_launch_scripts_answers_each_script_installed_with_its_hash() {
    // Given a cached script on the build box and a shell that installs and probes
    let world = a_world(HostPower::Running);
    answer(
        &world
            .call(
                PUT_HOST_LAUNCH_SCRIPT,
                json!({ "host_id": BUILD_BOX, "name": "tddy-start-session", "body": "abc" }),
            )
            .await,
    );
    world.shells.shell(BUILD_BOX).answers_when(|request| {
        if request.command.contains("--probe") {
            Some(ExecOutput::succeeded("probe ok: bash tmux git"))
        } else {
            Some(ExecOutput::succeeded(""))
        }
    });

    // When the install tool runs
    let outcome = answer(
        &world
            .call(INSTALL_HOST_LAUNCH_SCRIPTS, json!({ "host_id": BUILD_BOX }))
            .await,
    );

    // Then the install's own answer says the script is installed with its hash
    let script = &outcome["installed"][0];
    assert_eq!(script["installed"], json!(true), "{outcome}");
    assert_eq!(script["installed_sha256"], script["sha256"], "{outcome}");
}

#[tokio::test]
async fn probe_host_launch_scripts_answers_the_installed_start_scripts_probe() {
    // Given the build box on the caller's roster and a shell that probes clean
    let world = a_world(HostPower::Running);
    world.shells.shell(BUILD_BOX).answers_when(|request| {
        if request.command.contains("--probe") {
            Some(ExecOutput::succeeded("probe ok: bash tmux git"))
        } else {
            Some(ExecOutput::succeeded(""))
        }
    });

    // When the probe tool runs
    let outcome = answer(
        &world
            .call(PROBE_HOST_LAUNCH_SCRIPTS, json!({ "host_id": BUILD_BOX }))
            .await,
    );

    // Then the probe's output comes back, starting nothing
    assert_eq!(outcome["probe_output"], json!("probe ok: bash tmux git"));
    assert_eq!(outcome["host_id"], json!(BUILD_BOX));
}

#[tokio::test]
async fn an_install_for_a_host_off_the_roster_is_refused() {
    // Given — GPU is known but not on the roster
    let world = a_world(HostPower::Running);

    // When an install is asked for it
    let refused = world
        .call(INSTALL_HOST_LAUNCH_SCRIPTS, json!({ "host_id": GPU }))
        .await;

    // Then it is refused, naming the host
    assert!(refused.is_error);
    assert_eq!(
        refused.error_message,
        format!("{GPU} is not on this session's hosts roster")
    );
}

#[tokio::test]
async fn a_launch_script_for_a_host_off_the_roster_is_refused() {
    // Given — GPU is known but not on the roster
    let world = a_world(HostPower::Running);

    // When a script is put for it
    let refused = world
        .call(
            PUT_HOST_LAUNCH_SCRIPT,
            json!({ "host_id": GPU, "name": "tddy-start-session", "body": "x" }),
        )
        .await;

    // Then it is refused, naming the host
    assert!(refused.is_error);
    assert_eq!(
        refused.error_message,
        format!("{GPU} is not on this session's hosts roster")
    );
}

#[tokio::test]
async fn a_host_not_on_the_callers_roster_is_refused() {
    // Given — GPU is known but not on the roster
    let world = a_world(HostPower::Running);

    // When
    let refused = world.call(START_HOST, json!({ "host_id": GPU })).await;

    // Then
    assert!(refused.is_error);
    assert_eq!(
        refused.error_message,
        format!("{GPU} is not on this session's hosts roster")
    );
}
