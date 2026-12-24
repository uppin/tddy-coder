//! Acceptance-test harness for the real `tddy-supervisor` binary.
//!
//! Tests drive the actual process over its actual socket. The only thing that differs from a
//! production host is what the config points at: managed services are shell scripts in a temp
//! directory, and the cgroup base is a temp directory instead of `/sys/fs/cgroup`. The
//! supervisor takes the same code path either way.
//!
//! Privilege drop is a no-op in these tests because the config declares the user that is
//! already running them — everything else (fork, exec, reap, backoff, socket bind, peer
//! credential authorization, RPC) is real.
//!
//! ⚠️ Which is why every test that makes the supervisor *spawn* something carries
//! `#[cfg(target_os = "linux")]`. The first step of every pre-exec plan is `PR_SET_PDEATHSIG`, and
//! off Linux `spawn_broker` refuses it rather than skipping it — a child it cannot tie to the
//! supervisor's lifetime is one it will not start — so the spawn fails by design. The gates mark
//! the tests whose subject is a live child; everything the supervisor decides without forking
//! (peer authorization, policy denials, scope bookkeeping, config) is asserted on every host.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tddy_supervisor::{
    AppliedLimits, ScopeHandle, ServiceState, ServiceStatus, SupervisorClient, SupervisorError,
};
use tempfile::TempDir;

const READY_TIMEOUT: Duration = Duration::from_secs(10);
const SETTLE_TIMEOUT: Duration = Duration::from_secs(15);
const POLL_INTERVAL: Duration = Duration::from_millis(25);

// ---------------------------------------------------------------------------------------------
// Managed-service fixtures
// ---------------------------------------------------------------------------------------------

/// Declaration of a service the supervisor should manage, plus the script that backs it.
pub struct ServiceFixture {
    name: String,
    body: String,
    max_retries: u32,
    initial_backoff_ms: u64,
    stability_threshold_ms: u64,
    declares_socket: bool,
    declares_host_socket: bool,
    serves_users: bool,
    env: Vec<(String, String)>,
}

/// A managed service that stays alive until something kills it.
pub fn a_service(name: &str) -> ServiceFixture {
    ServiceFixture {
        name: name.to_string(),
        body: "exec sleep 600".to_string(),
        max_retries: 5,
        initial_backoff_ms: 20,
        stability_threshold_ms: 10_000,
        declares_socket: false,
        declares_host_socket: false,
        serves_users: false,
        env: Vec::new(),
    }
}

impl ServiceFixture {
    /// Runs until killed. This is the default.
    pub fn that_stays_alive(mut self) -> Self {
        self.body = "exec sleep 600".to_string();
        self
    }

    /// Exits with a failure status the moment it is exec'd.
    pub fn that_exits_immediately(mut self) -> Self {
        self.body = "exit 1".to_string();
        self
    }

    /// Declares a listening socket for the supervisor to create as root and hand over, and makes
    /// the script report what it actually received.
    pub fn with_a_listening_socket(mut self) -> Self {
        self.declares_socket = true;
        self.body = HANDOFF_REPORT_BODY.to_string();
        self
    }

    /// Also declares a host socket for the account running the tests, at descriptor 4.
    /// Superseded by `serving_users` with a mapping (`#agent-tools` 31/32): the merged per-user
    /// socket is derived from `users.yaml`, never declared.
    pub fn with_a_host_socket_for_the_current_user(self) -> Self {
        self.serving_users()
    }

    /// Declares `serves_users: true`: the service is handed one `user.<os user>` socket per user
    /// `users.yaml` maps, and told the file's path (`#agent-tools` 31/32). Needs a listening socket
    /// and a mapping (`mapping_the_current_user_as`).
    pub fn serving_users(mut self) -> Self {
        self.serves_users = true;
        self
    }

    /// Keeps the reporting body but withdraws the socket declaration, so a test can tell the
    /// difference between "reported nothing" and "was handed nothing".
    pub fn declaring_no_socket(mut self) -> Self {
        self.declares_socket = false;
        self
    }

    /// Declares `key: value` in the service's `env:` block.
    pub fn with_env(mut self, key: &str, value: &str) -> Self {
        self.env.push((key.to_string(), value.to_string()));
        self
    }

    pub fn with_max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = max_retries;
        self
    }

    pub fn with_initial_backoff_ms(mut self, initial_backoff_ms: u64) -> Self {
        self.initial_backoff_ms = initial_backoff_ms;
        self
    }

    /// Uptime after which the supervisor should consider the service healthy and reset backoff.
    pub fn with_stability_threshold_ms(mut self, stability_threshold_ms: u64) -> Self {
        self.stability_threshold_ms = stability_threshold_ms;
        self
    }
}

// ---------------------------------------------------------------------------------------------
// Supervisor fixture
// ---------------------------------------------------------------------------------------------

pub struct SupervisorFixture {
    services: Vec<ServiceFixture>,
    allowed_session_users: Vec<String>,
    allowed_mount_roots: Vec<PathBuf>,
    exec_roots: Vec<PathBuf>,
    memory_max_ceiling: Option<u64>,
    cpu_max_ceiling: Option<String>,
    pids_max_ceiling: Option<u64>,
    shutdown_grace_secs: u64,
    /// GitHub logins `users.yaml` maps to the account running the tests; `None` writes no file.
    current_user_logins: Option<Vec<String>>,
}

/// A supervisor with no declared services and an empty spawn policy — deny-everything defaults.
pub fn a_supervisor() -> SupervisorFixture {
    SupervisorFixture {
        services: Vec::new(),
        allowed_session_users: Vec::new(),
        allowed_mount_roots: Vec::new(),
        exec_roots: Vec::new(),
        memory_max_ceiling: None,
        cpu_max_ceiling: None,
        pids_max_ceiling: None,
        shutdown_grace_secs: 2,
        current_user_logins: None,
    }
}

impl SupervisorFixture {
    pub fn managing(mut self, service: ServiceFixture) -> Self {
        self.services.push(service);
        self
    }

    pub fn allowing_session_user(mut self, user: &str) -> Self {
        self.allowed_session_users.push(user.to_string());
        self
    }

    /// Allow sessions to run as whoever is running the tests.
    pub fn allowing_the_current_user(mut self) -> Self {
        self.allowed_session_users.push(current_username());
        self
    }

    /// Name `path` — a directory or one file — under `spawn_policy.exec_roots` (`#agent-tools` 32).
    pub fn with_exec_root(mut self, path: &Path) -> Self {
        self.exec_roots.push(path.to_path_buf());
        self
    }

    pub fn allowing_mount_root(mut self, path: &Path) -> Self {
        self.allowed_mount_roots.push(path.to_path_buf());
        self
    }

    pub fn with_memory_ceiling(mut self, bytes: u64) -> Self {
        self.memory_max_ceiling = Some(bytes);
        self
    }

    pub fn with_cpu_ceiling(mut self, cpu_max: &str) -> Self {
        self.cpu_max_ceiling = Some(cpu_max.to_string());
        self
    }

    pub fn with_pids_ceiling(mut self, pids: u64) -> Self {
        self.pids_max_ceiling = Some(pids);
        self
    }

    /// Write a `users.yaml` mapping each of `logins` to the account running the tests, and point
    /// `supervisor.yaml`'s `users:` block at it (`#agent-tools` 31/32).
    pub fn mapping_the_current_user_as(mut self, logins: &[&str]) -> Self {
        self.current_user_logins = Some(logins.iter().map(|login| login.to_string()).collect());
        self
    }

    /// Launch the real binary and wait until its socket accepts connections.
    pub async fn start(self) -> RunningSupervisor {
        let workspace = TempDir::new().expect("create supervisor test workspace");
        let root = workspace.path().to_path_buf();
        let socket_path = root.join("supervisor.sock");
        let cgroup_base = root.join("cgroup");
        fs::create_dir_all(&cgroup_base).expect("create cgroup base");

        let user = current_username();
        let mut service_yaml = String::new();
        for service in &self.services {
            let script = write_service_script(&root, service);
            service_yaml.push_str(&format!(
                concat!(
                    "  - name: {name}\n",
                    "    exec_start: {script}\n",
                    "    user: {user}\n",
                    "    restart:\n",
                    "      max_retries: {max_retries}\n",
                    "      initial_backoff_ms: {initial_backoff_ms}\n",
                    "      max_backoff_ms: 1000\n",
                    "      stability_threshold_ms: {stability_threshold_ms}\n",
                    "{env}{socket}{host_sockets}{serves_users}",
                ),
                name = service.name,
                script = script.display(),
                user = user,
                max_retries = service.max_retries,
                initial_backoff_ms = service.initial_backoff_ms,
                stability_threshold_ms = service.stability_threshold_ms,
                env = if service.env.is_empty() {
                    String::new()
                } else {
                    let entries: String = service
                        .env
                        .iter()
                        .map(|(key, value)| format!("      {key}: \"{value}\"\n"))
                        .collect();
                    format!("    env:\n{entries}")
                },
                socket = if service.declares_socket {
                    format!(
                        "    socket:\n      path: {}\n      mode: \"0660\"\n",
                        service_socket_path(&root, &service.name).display()
                    )
                } else {
                    String::new()
                },
                host_sockets = if service.declares_host_socket {
                    format!(
                        "    host_sockets:\n      - user: {user}\n        path: {}\n",
                        host_socket_path(&root, &service.name, &user).display()
                    )
                } else {
                    String::new()
                },
                serves_users = if service.serves_users {
                    "    serves_users: true\n".to_string()
                } else {
                    String::new()
                },
            ));
        }

        let mut user_rows: Vec<(String, String)> = Vec::new();
        if let Some(logins) = &self.current_user_logins {
            for login in logins {
                user_rows.push((login.clone(), user.clone()));
            }
        }
        for (index, allowed) in self.allowed_session_users.iter().enumerate() {
            if !user_rows.iter().any(|(_, os_user)| os_user == allowed) {
                user_rows.push((format!("session-user-{index}"), allowed.clone()));
            }
        }
        let users_yaml = if !user_rows.is_empty() || self.current_user_logins.is_some() {
            write_users_rows(&root, &user_rows);
            format!(
                "users:\n  file: {}\n  sockets_dir: {}\n",
                users_file_path(&root).display(),
                user_sockets_dir(&root).display()
            )
        } else {
            String::new()
        };

        let config_yaml = format!(
            concat!(
                "socket:\n",
                "  path: {socket}\n",
                "  mode: \"0600\"\n",
                "shutdown_grace_secs: {grace}\n",
                "services:\n{services}",
                "spawn_policy:\n",
                "  allowed_mount_roots: [{mount_roots}]\n",
                "  exec_roots: [{exec_roots}]\n",
                "cgroup:\n",
                "  base_override: {base}\n",
                "  mount_root: {base}\n",
                "  controllers: [memory, cpu, pids]\n",
                "  supervisor_leaf: supervisor\n",
                "{ceilings}",
                "{users_yaml}",
            ),
            socket = socket_path.display(),
            grace = self.shutdown_grace_secs,
            services = if service_yaml.is_empty() {
                "  []\n".to_string()
            } else {
                service_yaml
            },
            mount_roots = yaml_list(
                &self
                    .allowed_mount_roots
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
            ),
            exec_roots = yaml_list(
                &self
                    .exec_roots
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
            ),
            base = cgroup_base.display(),
            ceilings = self.ceilings_yaml(),
            users_yaml = users_yaml,
        );

        let config_path = root.join("supervisor.yaml");
        fs::write(&config_path, &config_yaml).expect("write supervisor config");

        let supervisor_bin = fs::canonicalize(env!("CARGO_BIN_EXE_tddy-supervisor"))
            .expect("resolve tddy-supervisor binary");
        let process = Command::new(supervisor_bin)
            .arg("--config")
            .arg(&config_path)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("launch tddy-supervisor");

        let mut running = RunningSupervisor {
            workspace,
            process: Some(process),
            socket_path,
            cgroup_base,
            config_yaml,
        };
        running.await_ready().await;
        running
    }

    fn ceilings_yaml(&self) -> String {
        let mut yaml = String::new();
        if let Some(memory) = self.memory_max_ceiling {
            yaml.push_str(&format!("  memory_max_ceiling: {memory}\n"));
        }
        if let Some(cpu) = &self.cpu_max_ceiling {
            yaml.push_str(&format!("  cpu_max_ceiling: \"{cpu}\"\n"));
        }
        if let Some(pids) = self.pids_max_ceiling {
            yaml.push_str(&format!("  pids_max_ceiling: {pids}\n"));
        }
        yaml
    }
}

/// A live supervisor process. Killed on drop so a failing test cannot leak `sleep` processes.
pub struct RunningSupervisor {
    workspace: TempDir,
    process: Option<Child>,
    socket_path: PathBuf,
    cgroup_base: PathBuf,
    config_yaml: String,
}

impl RunningSupervisor {
    pub fn socket_path(&self) -> &Path {
        &self.socket_path
    }

    pub fn cgroup_base(&self) -> &Path {
        &self.cgroup_base
    }

    pub fn pid(&self) -> u32 {
        self.process.as_ref().expect("supervisor is running").id()
    }

    pub async fn client(&self) -> SupervisorClient {
        SupervisorClient::connect(&self.socket_path)
            .await
            .expect("connect to the supervisor socket")
    }

    /// What the named service reported about the socket handover it received.
    pub async fn await_handoff_report(&self, service: &str) -> BTreeMap<String, String> {
        let path = handoff_report_path(self.workspace.path(), service);
        let deadline = Instant::now() + SETTLE_TIMEOUT;
        while Instant::now() < deadline {
            if let Ok(contents) = fs::read_to_string(&path) {
                let report: BTreeMap<String, String> = contents
                    .lines()
                    .filter_map(|line| line.split_once('='))
                    .map(|(key, value)| (key.to_string(), value.to_string()))
                    .collect();
                if report.contains_key("fd3") {
                    return report;
                }
            }
            tokio::time::sleep(POLL_INTERVAL).await;
        }
        panic!(
            "service '{service}' never reported a socket handover at {}",
            path.display()
        );
    }

    /// Poll until the named session reports `Exited`, then return its final status.
    pub async fn await_session_exit(
        &self,
        client: &SupervisorClient,
        pid: u32,
    ) -> tddy_supervisor::SessionStatus {
        let deadline = Instant::now() + SETTLE_TIMEOUT;
        let mut last = None;
        while Instant::now() < deadline {
            let status = client.session_status(pid).await.expect("session status");
            if status.state == tddy_supervisor::SessionState::Exited {
                return status;
            }
            last = Some(status);
            tokio::time::sleep(POLL_INTERVAL).await;
        }
        panic!("session {pid} never reported Exited; last status was {last:?}");
    }

    /// Discard a previous handover report, so a later `await_handoff_report` can only observe a
    /// fresh one rather than re-reading the dead instance's.
    pub fn clear_handoff_report(&self, service: &str) {
        let path = handoff_report_path(self.workspace.path(), service);
        if path.exists() {
            fs::remove_file(&path).expect("clear the handoff report");
        }
    }

    /// Rewrite `users.yaml` so it maps each of `logins` to the account running the tests.
    pub fn remap_the_current_user_as(&self, logins: &[&str]) {
        write_users_file(
            self.workspace.path(),
            &logins
                .iter()
                .map(|login| login.to_string())
                .collect::<Vec<_>>(),
        );
    }

    /// The `users.yaml` the supervisor was pointed at.
    pub fn users_file_path(&self) -> PathBuf {
        users_file_path(self.workspace.path())
    }

    /// Where the current user's daemon socket should have been derived: `<sockets_dir>/<user>/daemon.sock`.
    pub fn derived_user_socket_path(&self) -> PathBuf {
        user_sockets_dir(self.workspace.path())
            .join(current_username())
            .join("daemon.sock")
    }

    /// Path the named service's declared socket should have been bound at.
    pub fn declared_socket_path(&self, service: &str) -> PathBuf {
        service_socket_path(self.workspace.path(), service)
    }

    /// Path the named service's host socket for the current user should have been bound at.
    pub fn declared_host_socket_path(&self, service: &str) -> PathBuf {
        host_socket_path(self.workspace.path(), service, &current_username())
    }

    /// Every pid the named service's script has recorded across all of its starts, in order.
    pub fn recorded_starts(&self, service: &str) -> Vec<u32> {
        let log = self.workspace.path().join(format!("{service}.starts"));
        let Ok(contents) = fs::read_to_string(&log) else {
            return Vec::new();
        };
        contents
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| line.trim().parse().expect("recorded start pid"))
            .collect()
    }

    /// Block until the named service reports `state`, then return its status.
    pub async fn await_service_state(&self, service: &str, state: ServiceState) -> ServiceStatus {
        let client = self.client().await;
        let deadline = Instant::now() + SETTLE_TIMEOUT;
        let mut last = None;
        while Instant::now() < deadline {
            let status = client
                .service_status(service)
                .await
                .expect("read service status");
            if status.state == state {
                return status;
            }
            last = Some(status);
            tokio::time::sleep(POLL_INTERVAL).await;
        }
        panic!("service '{service}' never reached {state:?}; last status was {last:?}");
    }

    /// Block until the named service reports a pid different from `previous`.
    pub async fn await_service_restart(&self, service: &str, previous: u32) -> ServiceStatus {
        let client = self.client().await;
        let deadline = Instant::now() + SETTLE_TIMEOUT;
        while Instant::now() < deadline {
            let status = client
                .service_status(service)
                .await
                .expect("read service status");
            if status.state == ServiceState::Running && status.pid != Some(previous) {
                return status;
            }
            tokio::time::sleep(POLL_INTERVAL).await;
        }
        panic!("service '{service}' was never restarted away from pid {previous}");
    }

    /// Block until the named service's script has recorded `count` starts.
    pub async fn await_recorded_starts(&self, service: &str, count: usize) -> Vec<u32> {
        let deadline = Instant::now() + SETTLE_TIMEOUT;
        while Instant::now() < deadline {
            let starts = self.recorded_starts(service);
            if starts.len() >= count {
                return starts;
            }
            tokio::time::sleep(POLL_INTERVAL).await;
        }
        panic!(
            "service '{service}' recorded {} starts, expected {count}",
            self.recorded_starts(service).len()
        );
    }

    /// Send `SIGTERM` and wait for the supervisor to exit.
    pub async fn terminate(&mut self) {
        let pid = self.pid() as i32;
        // SAFETY: `pid` is our own direct child, still unreaped, so it cannot have been recycled.
        unsafe { libc::kill(pid, libc::SIGTERM) };
        let mut process = self.process.take().expect("supervisor is running");
        let deadline = Instant::now() + SETTLE_TIMEOUT;
        while Instant::now() < deadline {
            if process.try_wait().expect("poll supervisor").is_some() {
                return;
            }
            tokio::time::sleep(POLL_INTERVAL).await;
        }
        let _ = process.kill();
        let _ = process.wait();
        panic!("supervisor did not exit within {SETTLE_TIMEOUT:?} of SIGTERM");
    }

    /// Block until the supervisor actually answers on its socket.
    ///
    /// Waiting for the socket *file* is not the same as waiting for a live supervisor: dropping a
    /// `UnixListener` does not unlink its inode, so a supervisor that dies at any point after it
    /// binds — while starting its declared services, say — leaves the path behind. A fixture that
    /// stops watching the child the moment that file appears therefore calls the start a success,
    /// and the death resurfaces later as an unexplained `Connection refused` from whichever RPC
    /// the test happens to make first. So poll both the connect and the child's exit status for
    /// the whole window, and report an exit as an exit.
    async fn await_ready(&mut self) {
        let deadline = Instant::now() + READY_TIMEOUT;
        // Assigned by the failed connect below. The deadline check that reports it is only
        // reachable after an attempt has been made, so there is no "never attempted" state to name.
        let mut last_error;
        loop {
            if let Some(status) = self
                .process
                .as_mut()
                .expect("supervisor is running")
                .try_wait()
                .expect("poll supervisor")
            {
                // Safe to read stderr to EOF only here: the child is confirmed dead, so its end
                // of the pipe is closed and the read cannot block.
                panic!(
                    "supervisor exited with {status} before answering on its socket\n\
                     --- stderr ---\n{}\n--- config ---\n{}",
                    self.drain_stderr(),
                    self.config_yaml
                );
            }
            match SupervisorClient::connect(&self.socket_path).await {
                Ok(_) => return,
                Err(e) => last_error = e.to_string(),
            }
            if Instant::now() >= deadline {
                panic!(
                    "supervisor never answered on {} within {READY_TIMEOUT:?}; last connect \
                     error: {last_error}",
                    self.socket_path.display()
                );
            }
            tokio::time::sleep(POLL_INTERVAL).await;
        }
    }

    /// Reads the supervisor's stderr to EOF. **Only call this once the process is confirmed
    /// exited** — against a live child the read blocks until it closes the pipe.
    fn drain_stderr(&mut self) -> String {
        use std::io::Read;
        let mut buffer = String::new();
        if let Some(stderr) = self
            .process
            .as_mut()
            .and_then(|process| process.stderr.as_mut())
        {
            let _ = stderr.read_to_string(&mut buffer);
        }
        buffer
    }
}

impl Drop for RunningSupervisor {
    fn drop(&mut self) {
        if let Some(mut process) = self.process.take() {
            let _ = process.kill();
            let _ = process.wait();
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Session tool fixtures
// ---------------------------------------------------------------------------------------------

/// A directory whose every ancestor up to `/` passes `is_trusted_exec_path_entry` (root or this
/// account's euid, neither group- nor world-writable).
///
/// Cargo sets `CARGO_TARGET_TMPDIR` at compile time, while Bazel does not; and on Ubuntu hosts
/// with default `umask 0002`, a checkout or Bazel output base can sit under a `0775` directory
/// (`Code/` or `.cache/bazel-default/`), which the supervisor's exec gate rightly refuses. Probe
/// `CARGO_TARGET_TMPDIR` first when compiled by cargo, then `XDG_RUNTIME_DIR`, then the OS
/// account's home directory from `getpwuid` (which works under `env -i` / Bazel strict action env),
/// creating missing subdirectories with explicit mode `0700`.
fn the_trusted_tmp_root() -> PathBuf {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    use tddy_supervisor::policy::is_trusted_exec_path_entry;

    // SAFETY: reads this process's own effective uid.
    let euid = unsafe { libc::geteuid() };
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(cargo_tmp) = option_env!("CARGO_TARGET_TMPDIR") {
        candidates.push(PathBuf::from(cargo_tmp));
    }
    if let Some(runtime_dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        candidates.push(PathBuf::from(runtime_dir).join("tddy-supervisor-tests"));
    }
    // SAFETY: `getpwuid` returns a pointer into static storage read immediately.
    let home = unsafe {
        let entry = libc::getpwuid(euid);
        if entry.is_null() || (*entry).pw_dir.is_null() {
            None
        } else {
            Some(PathBuf::from(
                std::ffi::CStr::from_ptr((*entry).pw_dir)
                    .to_string_lossy()
                    .into_owned(),
            ))
        }
    };
    if let Some(home) = home {
        candidates.push(home.join(".cache/tddy-supervisor-tests"));
    }

    let mut reasons = Vec::new();
    for candidate in candidates {
        let mut probe = candidate.as_path();
        let mut missing = Vec::new();
        while !probe.exists() {
            let Some(name) = probe.file_name() else {
                break;
            };
            missing.push(name.to_os_string());
            let Some(parent) = probe.parent() else {
                break;
            };
            probe = parent;
        }
        let Ok(canonical_existing) = probe.canonicalize() else {
            reasons.push(format!(
                "{}: cannot canonicalize {}",
                candidate.display(),
                probe.display()
            ));
            continue;
        };
        if let Some(bad) = canonical_existing.ancestors().find_map(|anc| {
            let meta = fs::metadata(anc).ok()?;
            let uid = meta.uid();
            let mode = meta.mode();
            (!is_trusted_exec_path_entry(uid, mode, euid))
                .then(|| format!("{} (uid={uid}, mode={:o})", anc.display(), mode & 0o7777))
        }) {
            reasons.push(format!("{}: untrusted ancestor {bad}", candidate.display()));
            continue;
        }
        let mut cur = canonical_existing;
        let mut created_ok = true;
        for name in missing.into_iter().rev() {
            cur.push(name);
            let res = fs::DirBuilder::new().mode(0o700).create(&cur);
            if let Err(err) = res {
                if err.kind() != std::io::ErrorKind::AlreadyExists {
                    reasons.push(format!(
                        "{}: create {} failed: {err}",
                        candidate.display(),
                        cur.display()
                    ));
                    created_ok = false;
                    break;
                }
            } else {
                let _ = fs::set_permissions(&cur, fs::Permissions::from_mode(0o700));
            }
        }
        if !created_ok {
            continue;
        }
        if let Ok(resolved) = cur.canonicalize() {
            let all_ok = resolved.ancestors().all(|anc| {
                fs::metadata(anc)
                    .is_ok_and(|meta| is_trusted_exec_path_entry(meta.uid(), meta.mode(), euid))
            });
            if all_ok {
                return resolved;
            }
        }
    }
    panic!(
        "no trusted directory base for supervisor tool fixtures (every ancestor up to `/` must \
         be owned by uid 0 or uid {euid} with mode & 0o022 == 0):\n{}",
        reasons.join("\n")
    );
}

fn a_trusted_workspace() -> TempDir {
    let workspace = TempDir::new_in(the_trusted_tmp_root()).expect("create tool workspace");
    fs::set_permissions(workspace.path(), fs::Permissions::from_mode(0o755))
        .expect("make the tool workspace readable");
    workspace
}

/// A script that records the pid of whichever process exec'd it, then stays alive.
pub struct ToolFixture {
    path: PathBuf,
    parent_pid_log: PathBuf,
    _workspace: TempDir,
}

/// A tool that exits immediately with `code`, for asserting on reported exit statuses.
pub fn a_tool_that_exits_with(code: i32) -> ToolFixture {
    let workspace = a_trusted_workspace();
    let path = workspace.path().join("exiting-tool");
    let parent_pid_log = workspace.path().join("parent.pid");
    write_script(&path, &format!("exit {code}"));
    ToolFixture {
        path,
        parent_pid_log,
        _workspace: workspace,
    }
}

/// A harness stand-in that echoes its stdin to its stdout, for asserting on a relayed spawn.
pub fn a_tool_that_echoes_its_stdin() -> ToolFixture {
    let workspace = a_trusted_workspace();
    let path = workspace.path().join("echoing-tool");
    let parent_pid_log = workspace.path().join("parent.pid");
    write_script(&path, "exec cat");
    ToolFixture {
        path,
        parent_pid_log,
        _workspace: workspace,
    }
}

/// A tool that prints the environment it was started with, one `NAME=value` per line, and exits.
pub fn a_tool_that_prints_its_environment() -> ToolFixture {
    let workspace = a_trusted_workspace();
    let path = workspace.path().join("environment-printing-tool");
    let parent_pid_log = workspace.path().join("parent.pid");
    write_script(&path, "exec /usr/bin/env");
    ToolFixture {
        path,
        parent_pid_log,
        _workspace: workspace,
    }
}

pub fn a_tool_that_records_its_parent() -> ToolFixture {
    let workspace = a_trusted_workspace();
    let path = workspace.path().join("recording-tool");
    let parent_pid_log = workspace.path().join("parent.pid");
    write_script(
        &path,
        &format!(
            concat!(
                "{{\n",
                // Field 5 of /proc/self/stat is the process group id. Asked of the kernel rather
                // than inferred, because a shell has no portable way to report its own pgid.
                "  echo \"ppid=$PPID\"\n",
                "  echo \"pgid=$(awk '{{print $5}}' /proc/self/stat)\"\n",
                "  echo \"pid=$$\"\n",
                "  echo \"supervisor_socket=${{TDDY_SUPERVISOR_SOCKET:-unset}}\"\n",
                "}} > {log}\n",
                "exec sleep 600",
            ),
            log = parent_pid_log.display()
        ),
    );
    ToolFixture {
        path,
        parent_pid_log,
        _workspace: workspace,
    }
}

/// A tool the exec gate can trust: in a directory only the account running the tests can write,
/// all the way up — under the build's `target/tmp`, never `/tmp`, which is sticky but
/// world-writable and so refused (`#agent-tools` 32/32). `body` follows the `#!/bin/sh` line.
pub fn a_trusted_tool(name: &str, body: &str) -> ToolFixture {
    let workspace =
        TempDir::new_in(the_trusted_tmp_root()).expect("create a trusted tool workspace");
    fs::set_permissions(workspace.path(), fs::Permissions::from_mode(0o755))
        .expect("make the tool workspace readable");
    let path = workspace
        .path()
        .canonicalize()
        .expect("resolve the tool workspace")
        .join(name);
    let parent_pid_log = workspace.path().join("parent.pid");
    write_script(&path, body);
    ToolFixture {
        path,
        parent_pid_log,
        _workspace: workspace,
    }
}

impl ToolFixture {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The directory the tool lives in — what an `exec_roots` directory entry would name.
    pub fn directory(&self) -> &Path {
        self.path.parent().expect("a tool lives in a directory")
    }

    /// Block until the tool has recorded its own process group id.
    pub async fn await_recorded_process_group(&self) -> u32 {
        self.await_report()
            .await
            .get("pgid")
            .and_then(|value| value.parse().ok())
            .expect("tool recorded a process group id")
    }

    /// Block until the tool has recorded its own pid.
    pub async fn await_recorded_pid(&self) -> u32 {
        self.await_report()
            .await
            .get("pid")
            .and_then(|value| value.parse().ok())
            .expect("tool recorded its own pid")
    }

    /// Block until the tool has recorded the supervisor socket it was told, or `unset`.
    pub async fn await_recorded_supervisor_socket(&self) -> String {
        self.await_report()
            .await
            .get("supervisor_socket")
            .cloned()
            .expect("tool recorded the supervisor socket variable")
    }

    async fn await_report(&self) -> BTreeMap<String, String> {
        let deadline = Instant::now() + SETTLE_TIMEOUT;
        while Instant::now() < deadline {
            if let Ok(contents) = fs::read_to_string(&self.parent_pid_log) {
                let report: BTreeMap<String, String> = contents
                    .lines()
                    .filter_map(|line| line.split_once('='))
                    .map(|(key, value)| (key.to_string(), value.trim().to_string()))
                    .collect();
                if report.contains_key("pid") {
                    return report;
                }
            }
            tokio::time::sleep(POLL_INTERVAL).await;
        }
        panic!(
            "tool never wrote a complete report at {}",
            self.parent_pid_log.display()
        );
    }

    /// Block until the tool has recorded the pid of the process that exec'd it.
    pub async fn await_recorded_parent_pid(&self) -> u32 {
        self.await_report()
            .await
            .get("ppid")
            .and_then(|value| value.parse().ok())
            .expect("tool recorded a parent pid")
    }
}

// ---------------------------------------------------------------------------------------------
// Assertions
// ---------------------------------------------------------------------------------------------

pub trait ServiceStatusAssertions {
    fn assert_named(&self, name: &str) -> &Self;
    fn assert_state(&self, state: ServiceState) -> &Self;
    fn assert_running_with_a_live_pid(&self) -> &Self;
    fn assert_has_no_pid(&self) -> &Self;
    fn assert_restart_count(&self, restarts: u32) -> &Self;
    fn pid(&self) -> u32;
}

impl ServiceStatusAssertions for ServiceStatus {
    fn assert_named(&self, name: &str) -> &Self {
        assert_eq!(self.name, name, "service name mismatch");
        self
    }

    fn assert_state(&self, state: ServiceState) -> &Self {
        assert_eq!(self.state, state, "state of service '{}'", self.name);
        self
    }

    fn assert_running_with_a_live_pid(&self) -> &Self {
        self.assert_state(ServiceState::Running);
        let pid = self.pid();
        assert!(
            process_is_alive(pid),
            "service '{}' reports pid {pid} but no such process is alive",
            self.name
        );
        self
    }

    fn assert_has_no_pid(&self) -> &Self {
        assert_eq!(
            self.pid, None,
            "service '{}' should report no pid",
            self.name
        );
        self
    }

    fn assert_restart_count(&self, restarts: u32) -> &Self {
        assert_eq!(
            self.restarts, restarts,
            "restart count of service '{}'",
            self.name
        );
        self
    }

    fn pid(&self) -> u32 {
        self.pid
            .unwrap_or_else(|| panic!("service '{}' reported no pid", self.name))
    }
}

pub trait ServiceListAssertions {
    fn assert_names_in_order(&self, names: &[&str]) -> &Self;
}

impl ServiceListAssertions for Vec<ServiceStatus> {
    fn assert_names_in_order(&self, names: &[&str]) -> &Self {
        let actual: Vec<&str> = self.iter().map(|status| status.name.as_str()).collect();
        assert_eq!(actual, names, "declared service order mismatch");
        self
    }
}

pub trait ScopeAssertions {
    fn assert_applied_limits(&self, expected: AppliedLimits) -> &Self;
    fn assert_wrote(&self, file: &str, contents: &str) -> &Self;
    fn assert_directory_exists(&self) -> &Self;
}

impl ScopeAssertions for ScopeHandle {
    fn assert_applied_limits(&self, expected: AppliedLimits) -> &Self {
        assert_eq!(
            self.applied, expected,
            "applied limits of scope '{}'",
            self.name
        );
        self
    }

    fn assert_wrote(&self, file: &str, contents: &str) -> &Self {
        let path = self.path.join(file);
        let actual = fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
        assert_eq!(actual.trim(), contents, "contents of {}", path.display());
        self
    }

    fn assert_directory_exists(&self) -> &Self {
        assert!(
            self.path.is_dir(),
            "expected scope directory {} to exist",
            self.path.display()
        );
        self
    }
}

pub trait DenialAssertions {
    fn assert_denied_without_disclosure(self);
}

impl<T: std::fmt::Debug> DenialAssertions for Result<T, SupervisorError> {
    /// A denial must be opaque: the same variant and the same message whatever was refused, so a
    /// caller cannot probe for the existence of a user, a path or a scope.
    fn assert_denied_without_disclosure(self) {
        let error = self.expect_err("expected the request to be denied");
        assert_eq!(error, SupervisorError::Denied, "expected an opaque denial");
        assert_eq!(
            error.to_string(),
            "request denied",
            "denial message leaked detail"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------------

/// Process group id of `pid`, from field 5 of `/proc/<pid>/stat`.
///
/// Read rather than assumed: a process's group id is only its own pid when something made it a
/// group leader, which is exactly the property a caller may want to assert.
pub fn process_group_of(pid: u32) -> u32 {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat"))
        .unwrap_or_else(|error| panic!("read /proc/{pid}/stat: {error}"));
    // The comm field can contain spaces and parentheses, so fields are counted from after the
    // final ')' rather than by splitting the whole line.
    let after_comm = stat
        .rfind(')')
        .map(|index| &stat[index + 1..])
        .unwrap_or_else(|| panic!("malformed /proc/{pid}/stat: {stat}"));
    after_comm
        .split_whitespace()
        .nth(2)
        .and_then(|field| field.parse().ok())
        .unwrap_or_else(|| panic!("no pgid in /proc/{pid}/stat: {stat}"))
}

pub fn process_is_alive(pid: u32) -> bool {
    // SAFETY: signal 0 performs the permission and existence check without delivering a signal.
    unsafe { libc::kill(pid as i32, 0) == 0 }
}

pub fn current_username() -> String {
    let output = Command::new("id")
        .arg("-un")
        .output()
        .expect("resolve the current username with `id -un`");
    String::from_utf8(output.stdout)
        .expect("username is utf-8")
        .trim()
        .to_string()
}

fn write_service_script(root: &Path, service: &ServiceFixture) -> PathBuf {
    let path = root.join(format!("{}.sh", service.name));
    let log = root.join(format!("{}.starts", service.name));
    let body = service.body.replace(
        "__REPORT__",
        &handoff_report_path(root, &service.name)
            .display()
            .to_string(),
    );
    write_script(
        &path,
        &format!(
            "echo \"$$\" >> {log}\n{body}",
            log = log.display(),
            body = body
        ),
    );
    path
}

/// Where a socket-declaring service's script writes what the supervisor handed it.
fn handoff_report_path(root: &Path, service: &str) -> PathBuf {
    root.join(format!("{service}.handoff"))
}

/// `<root>/<service>-host-sockets/<user>/host.sock`: a directory per user, as the supervisor requires.
fn host_socket_path(root: &Path, service: &str, user: &str) -> PathBuf {
    root.join(format!("{service}-host-sockets"))
        .join(user)
        .join("host.sock")
}

fn users_file_path(root: &Path) -> PathBuf {
    root.join("users.yaml")
}

fn user_sockets_dir(root: &Path) -> PathBuf {
    root.join("user-sockets")
}

/// Write `users.yaml` rows atomically (rename), as an editor saving it would.
fn write_users_rows(root: &Path, rows: &[(String, String)]) {
    let body: String = rows
        .iter()
        .map(|(login, os_user)| format!("- {{github_user: {login}, os_user: {os_user}}}\n"))
        .collect();
    let staged = root.join("users.yaml.saving");
    fs::write(&staged, body).expect("write users.yaml");
    fs::set_permissions(&staged, fs::Permissions::from_mode(0o644)).expect("narrow users.yaml");
    fs::rename(&staged, users_file_path(root)).expect("save users.yaml");
}

/// Write `users.yaml` atomically (rename), as an editor saving it would, owner-only writable.
fn write_users_file(root: &Path, logins: &[String]) {
    let user = current_username();
    let rows: String = logins
        .iter()
        .map(|login| format!("- {{github_user: {login}, os_user: {user}}}\n"))
        .collect();
    let staged = root.join("users.yaml.saving");
    fs::write(&staged, rows).expect("write users.yaml");
    fs::set_permissions(&staged, fs::Permissions::from_mode(0o644)).expect("narrow users.yaml");
    fs::rename(&staged, users_file_path(root)).expect("save users.yaml");
}

fn service_socket_path(root: &Path, service: &str) -> PathBuf {
    root.join(format!("{service}.sock"))
}

/// What a service declaring a socket does first: record the handover it observed, then stay alive.
///
/// `test -S /proc/self/fd/3` is the honest check — it asks the kernel what fd 3 actually *is*,
/// rather than trusting `LISTEN_FDS` to be telling the truth about it.
const HANDOFF_REPORT_BODY: &str = "\
{
  echo \"listen_fds=${LISTEN_FDS:-unset}\"
  echo \"listen_pid=${LISTEN_PID:-unset}\"
  echo \"own_pid=$$\"
  echo \"listen_fdnames=${LISTEN_FDNAMES:-unset}\"
  echo \"supervisor_socket=${TDDY_SUPERVISOR_SOCKET:-unset}\"
  echo \"users_file=${TDDY_USERS_FILE:-unset}\"
  echo \"fd4_inode=$(stat -L -c %i /proc/self/fd/4 2>/dev/null || echo absent)\"
  if [ -S /proc/self/fd/4 ]; then echo \"fd4=socket\"; else echo \"fd4=absent\"; fi
  if [ -S /proc/self/fd/3 ]; then echo \"fd3=socket\"; else echo \"fd3=absent\"; fi
} > __REPORT__
exec sleep 600";

fn write_script(path: &Path, body: &str) {
    fs::write(path, format!("#!/bin/sh\n{body}\n")).expect("write script");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("make script executable");
}

fn yaml_list(items: &[String]) -> String {
    items
        .iter()
        .map(|item| format!("\"{item}\""))
        .collect::<Vec<_>>()
        .join(", ")
}
