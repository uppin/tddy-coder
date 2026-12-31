//! Stand-ins for the roster's ports: automatic hosts per session, a host directory, lifecycles with
//! a call counter, disk probes, a manual clock — and a roster over a tempdir sessions base where
//! `ada` holds session `orchestrator-1`.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tddy_host_roster::{
    AutoHost, DiskProbe, DiskProbeFailure, HostDescription, HostDirectory, HostRoster,
    HostRosterDeps, HostRosterStore, RosterClock, RosterSessionSource, ShellForHost,
};
use tddy_host_roster_api::api::roster_values::{HostDisk, RosterError, RosterHostKind};
use tddy_host_service_api::api::host_lifecycle::{
    HostLifecycle, HostLifecycleCapabilities, HostLifecycleError, HostLifecycleResolver,
    HostLifecycleState, HostPower, StartedTask,
};
use tddy_host_service_api::api::host_roster_port::RosterCaller;
use tddy_remote_shell_testing::{InMemoryShell, RemoteShell};
use tddy_task_api::api::Tasks;
use tddy_task_contract::MemTasks;

pub const SESSION: &str = "orchestrator-1";
pub const LAPTOP: &str = "laptop";
pub const DEVBOX: &str = "laptop/coder/coder-3f1c9a52@coder.example.com/ada/devbox";
pub const BUILD_BOX: &str = "laptop/ssh/build-box";
pub const GIB: u64 = 1024 * 1024 * 1024;

/// A host's lifecycle answer: its power and scheduled shutdown, or why it did not answer.
pub type LifecycleAnswer = Result<(HostPower, Option<u64>), String>;

/// A host's disk answer: free and total bytes, or why it did not answer.
pub type DiskAnswer = Result<(u64, u64), DiskProbeFailure>;

pub fn ada() -> RosterCaller {
    RosterCaller {
        subject: "ada-gh".to_string(),
        os_user: "ada".to_string(),
    }
}

pub fn bob() -> RosterCaller {
    RosterCaller {
        subject: "bob-gh".to_string(),
        os_user: "bob".to_string(),
    }
}

pub fn an_auto_host(host_id: &str, kind: RosterHostKind, via: &str) -> AutoHost {
    AutoHost {
        host_id: host_id.to_string(),
        label: host_id.rsplit('/').next().unwrap_or(host_id).to_string(),
        kind,
        via_session: via.to_string(),
    }
}

/// Automatic hosts per session id.
#[derive(Default)]
pub struct TheSessions {
    pub hosts: Mutex<BTreeMap<String, Vec<AutoHost>>>,
}

impl TheSessions {
    pub fn with(self, session: &str, hosts: Vec<AutoHost>) -> Self {
        self.hosts
            .lock()
            .unwrap()
            .insert(session.to_string(), hosts);
        self
    }

    pub fn set(&self, session: &str, hosts: Vec<AutoHost>) {
        self.hosts
            .lock()
            .unwrap()
            .insert(session.to_string(), hosts);
    }
}

#[async_trait]
impl RosterSessionSource for TheSessions {
    async fn auto_hosts(
        &self,
        _base: &Path,
        session_id: &str,
    ) -> Result<Vec<AutoHost>, RosterError> {
        Ok(self
            .hosts
            .lock()
            .unwrap()
            .get(session_id)
            .cloned()
            .unwrap_or_default())
    }
}

/// Hosts a person can add.
#[derive(Default)]
pub struct TheDirectory {
    pub known: Mutex<BTreeMap<String, HostDescription>>,
}

impl TheDirectory {
    pub fn knowing(self, host_id: &str, label: &str, kind: RosterHostKind) -> Self {
        self.known.lock().unwrap().insert(
            host_id.to_string(),
            HostDescription {
                label: label.to_string(),
                kind,
            },
        );
        self
    }
}

#[async_trait]
impl HostDirectory for TheDirectory {
    async fn describe(
        &self,
        _subject: &str,
        host_id: &str,
    ) -> Result<HostDescription, RosterError> {
        self.known
            .lock()
            .unwrap()
            .get(host_id)
            .cloned()
            .ok_or_else(|| RosterError::UnknownHost(host_id.to_string()))
    }
}

/// Lifecycle states per host, and how many times each was read.
#[derive(Default)]
pub struct TheLifecycles {
    pub states: Mutex<BTreeMap<String, LifecycleAnswer>>,
    pub reads: Mutex<BTreeMap<String, usize>>,
}

impl TheLifecycles {
    pub fn with(self, host_id: &str, power: HostPower, shutdown_at: Option<u64>) -> Self {
        self.set(host_id, power, shutdown_at);
        self
    }

    pub fn set(&self, host_id: &str, power: HostPower, shutdown_at: Option<u64>) {
        self.states
            .lock()
            .unwrap()
            .insert(host_id.to_string(), Ok((power, shutdown_at)));
    }

    pub fn unreachable(&self, host_id: &str, why: &str) {
        self.states
            .lock()
            .unwrap()
            .insert(host_id.to_string(), Err(why.to_string()));
    }

    pub fn reads_of(&self, host_id: &str) -> usize {
        self.reads
            .lock()
            .unwrap()
            .get(host_id)
            .copied()
            .unwrap_or(0)
    }
}

struct OneLifecycle {
    host_id: String,
    all: Arc<TheLifecycles>,
}

#[async_trait]
impl HostLifecycle for OneLifecycle {
    fn host_id(&self) -> &str {
        &self.host_id
    }

    fn capabilities(&self) -> HostLifecycleCapabilities {
        HostLifecycleCapabilities::START_STOP
    }

    async fn state(&self) -> Result<HostLifecycleState, HostLifecycleError> {
        *self
            .all
            .reads
            .lock()
            .unwrap()
            .entry(self.host_id.clone())
            .or_default() += 1;
        match self.all.states.lock().unwrap().get(&self.host_id).cloned() {
            Some(Ok((power, shutdown_at_unix_ms))) => Ok(HostLifecycleState {
                host_id: self.host_id.clone(),
                power,
                shutdown_at_unix_ms,
                capabilities: HostLifecycleCapabilities::START_STOP,
                observed_unix_ms: 0,
            }),
            Some(Err(why)) => Err(HostLifecycleError::Unreachable(why)),
            None => Ok(HostLifecycleState {
                host_id: self.host_id.clone(),
                power: HostPower::Unknown("no lifecycle".to_string()),
                shutdown_at_unix_ms: None,
                capabilities: HostLifecycleCapabilities::NONE,
                observed_unix_ms: 0,
            }),
        }
    }

    async fn start(
        &self,
        _tasks: &dyn Tasks,
        _by: &str,
    ) -> Result<StartedTask, HostLifecycleError> {
        panic!("the roster never starts a host")
    }

    async fn stop(&self, _tasks: &dyn Tasks, _by: &str) -> Result<StartedTask, HostLifecycleError> {
        panic!("the roster never stops a host")
    }
}

pub struct ResolverOver(pub Arc<TheLifecycles>);

#[async_trait]
impl HostLifecycleResolver for ResolverOver {
    async fn resolve(
        &self,
        _subject: &str,
        host_id: &str,
    ) -> Result<Arc<dyn HostLifecycle>, HostLifecycleError> {
        Ok(Arc::new(OneLifecycle {
            host_id: host_id.to_string(),
            all: Arc::clone(&self.0),
        }))
    }
}

/// Disk answers per host, and how many times each was asked.
#[derive(Default)]
pub struct TheDisks {
    pub answers: Mutex<BTreeMap<String, DiskAnswer>>,
    pub probes: AtomicUsize,
}

impl TheDisks {
    pub fn with(self, host_id: &str, free: u64, total: u64) -> Self {
        self.answers
            .lock()
            .unwrap()
            .insert(host_id.to_string(), Ok((free, total)));
        self
    }

    pub fn failing(self, host_id: &str, why: &str) -> Self {
        self.answers.lock().unwrap().insert(
            host_id.to_string(),
            Err(DiskProbeFailure::Unreachable(why.to_string())),
        );
        self
    }

    /// The host's daemon predates the disk probe: it answers, but cannot report disk.
    pub fn of_an_older_daemon(self, host_id: &str) -> Self {
        self.answers
            .lock()
            .unwrap()
            .insert(host_id.to_string(), Err(DiskProbeFailure::OlderDaemon));
        self
    }
}

pub struct DiskOver(pub Arc<TheDisks>, pub Arc<ManualClock>);

#[async_trait]
impl DiskProbe for DiskOver {
    async fn free_disk(
        &self,
        _subject: &str,
        host_id: &str,
        _kind: RosterHostKind,
    ) -> Result<HostDisk, DiskProbeFailure> {
        self.0.probes.fetch_add(1, Ordering::SeqCst);
        match self.0.answers.lock().unwrap().get(host_id).cloned() {
            Some(Ok((free_bytes, total_bytes))) => Ok(HostDisk {
                free_bytes,
                total_bytes,
                low: free_bytes < 25 * GIB,
                observed_unix_ms: self.1.now_unix_ms(),
            }),
            Some(Err(failure)) => Err(failure),
            None => Err(DiskProbeFailure::Unreachable(format!(
                "no disk answer for {host_id}"
            ))),
        }
    }
}

/// A clock the test moves.
pub struct ManualClock(pub AtomicU64);

impl ManualClock {
    pub fn at(unix_ms: u64) -> Arc<Self> {
        Arc::new(Self(AtomicU64::new(unix_ms)))
    }

    pub fn advance_secs(&self, secs: u64) {
        self.0.fetch_add(secs * 1000, Ordering::SeqCst);
    }
}

impl RosterClock for ManualClock {
    fn now_unix_ms(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// Remote shells per host, created on first use: a test that never installs or probes
/// never touches one, and one that does answers through the shell it pulls out.
#[derive(Default)]
pub struct TheShells {
    pub shells: Mutex<BTreeMap<String, InMemoryShell>>,
}

impl TheShells {
    /// The shell `host_id` resolves to, made on first ask so installs and probes run.
    pub fn shell(&self, host_id: &str) -> InMemoryShell {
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

/// A roster over a tempdir sessions base in which `ada` holds [`SESSION`].
pub struct ARoster {
    pub base: tempfile::TempDir,
    pub sessions: Arc<TheSessions>,
    pub directory: Arc<TheDirectory>,
    pub lifecycles: Arc<TheLifecycles>,
    pub disks: Arc<TheDisks>,
    pub shells: Arc<TheShells>,
    pub clock: Arc<ManualClock>,
    pub tasks: MemTasks,
}

pub const T0: u64 = 1_796_400_000_000;

pub fn a_roster_world(
    sessions: TheSessions,
    directory: TheDirectory,
    lifecycles: TheLifecycles,
    disks: TheDisks,
) -> ARoster {
    let base = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(base.path().join("ada/sessions").join(SESSION))
        .expect("ada's session dir");
    ARoster {
        base,
        sessions: Arc::new(sessions),
        directory: Arc::new(directory),
        lifecycles: Arc::new(lifecycles),
        disks: Arc::new(disks),
        shells: Arc::new(TheShells::default()),
        clock: ManualClock::at(T0),
        tasks: MemTasks::new(),
    }
}

impl ARoster {
    pub fn session_dir(&self) -> PathBuf {
        self.base.path().join("ada/sessions").join(SESSION)
    }

    /// A roster over this world (a new one over the same dirs reads what an earlier one wrote).
    pub fn roster(&self) -> HostRoster {
        self.roster_on(tddy_fs_testing::disk_fs())
    }

    /// [`ARoster::roster`] looking for session dirs through `fs`.
    pub fn roster_on(&self, fs: Arc<dyn tddy_fs_testing::Fs>) -> HostRoster {
        self.roster_holding(fs, Arc::new(self.tasks.clone()))
    }

    /// [`ARoster::roster_on`] reading its lifecycle tasks from `tasks`.
    pub fn roster_holding(
        &self,
        fs: Arc<dyn tddy_fs_testing::Fs>,
        tasks: Arc<dyn Tasks>,
    ) -> HostRoster {
        let base: PathBuf = self.base.path().to_path_buf();
        HostRoster::new(HostRosterDeps {
            fs,
            sessions_base_of: Arc::new(move |os_user: &str| Some(base.join(os_user))),
            store: HostRosterStore::new(Arc::new(tddy_fs_testing::DiskFs)),
            launch_scripts: tddy_host_roster::LaunchScriptStore::new(Arc::new(
                tddy_fs_testing::DiskFs,
            )),
            sessions: self.sessions.clone(),
            directory: self.directory.clone(),
            lifecycles: Arc::new(ResolverOver(self.lifecycles.clone())),
            tasks,
            disk: Arc::new(DiskOver(self.disks.clone(), self.clock.clone())),
            shells: Arc::clone(&self.shells) as Arc<dyn ShellForHost>,
            clock: self.clock.clone(),
            local_daemon_instance_id: LAPTOP.to_string(),
        })
    }
}
