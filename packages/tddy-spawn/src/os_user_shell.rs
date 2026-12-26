//! The daemon host, as a session's OS user, behind the remote-shell port (`#key-unlock` 1/7).
//!
//! The key loader (`tddy-ssh-key`) checks and loads a key through a `RemoteShell`, so one loader
//! serves a target and the daemon host alike. On the daemon host the key and the agent are the
//! session's OS user's: every command runs **as that user**, through the daemon's spawn backend —
//! the forked spawn worker, or the supervisor's relayed spawn when one is brokering (the tool must
//! then sit under the supervisor's `exec_roots`). Nothing runs as the daemon's own user.
//!
//! The two backends differ in what the transport can carry:
//!
//! - **Forked worker** — a local child of this process, its privilege dropped in `pre_exec`; all
//!   three pipes and the exit code are its own.
//! - **Supervisor relayed spawn** — the supervisor connects to private sockets of this process
//!   and relays stdin and stdout over one and the child's stderr over another
//!   (`tddy_supervisor::relay`); the exit code travels over `SessionStatus`, keyed by the pid the
//!   spawn returned. Caller stdin half-close (`SHUT_WR`) ends the child's stdin without stopping
//!   it, so a command that reads stdin to EOF still runs to its own exit.
//!
//! TODO(agent-key-loader): a relayed load's failure report and its wrong-passphrase retry read
//! `ssh-add`'s stderr tail, which the supervisor's relay does not carry — the relay protocol would
//! have to relay stderr (or the load would have to accept a degraded report) before the daemon-host
//! load is trusted on a supervised host.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use tddy_remote_shell::{
    command_head, run_to_end, stream, ChildOutput, ExecObserver, ExecOutput, ExecRequest,
    InteractiveCommand, InteractiveExit, RemoteShell, RemoteShellError, ShellAddress, StreamedExec,
    StreamedExit,
};
use tddy_supervisor::request::{SessionState, SpawnRelayedRequest};
use tddy_supervisor::SupervisorClient;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

use crate::supervisor_client::{connect_supervisor, SpawnBackendChoice};

#[cfg(unix)]
use tddy_daemon_kernel::privilege_drop::resolve_target_account;

/// The shell of the daemon host, and the program the supervisor is asked to run.
const SH: &str = "/bin/sh";

/// How long the supervisor gets to connect to the relay socket once it accepted the spawn.
const RELAY_ACCEPT_DEADLINE: Duration = Duration::from_secs(15);

/// How often a relayed command's exit is asked of the supervisor while it is still running.
const RELAY_EXIT_POLL: Duration = Duration::from_millis(100);

/// The longest socket path both Linux (108) and macOS (104) accept, with room for the NUL.
const MAX_SOCKET_PATH: usize = 100;

/// Commands on the daemon host, run as `os_user` through `backend`.
#[derive(Debug, Clone)]
pub struct OsUserShell {
    os_user: String,
    backend: SpawnBackendChoice,
    agent_socket: Option<PathBuf>,
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

impl OsUserShell {
    /// A shell running as `os_user` through `backend`.
    #[must_use]
    pub fn new(
        os_user: impl Into<String>,
        backend: SpawnBackendChoice,
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    ) -> Self {
        Self {
            os_user: os_user.into(),
            backend,
            agent_socket: None,
            fs,
        }
    }

    /// Every command sees `SSH_AUTH_SOCK=<socket>`: the user's agent, as the daemon resolved it
    /// (`clone_ssh_env::agent_socket_for`).
    #[must_use]
    pub fn with_agent_socket(mut self, socket: impl Into<PathBuf>) -> Self {
        self.agent_socket = Some(socket.into());
        self
    }

    /// The address the refusals and prompts name.
    fn of(&self) -> ShellAddress {
        ShellAddress::new("os-user", self.os_user.clone())
    }

    /// A `/bin/sh -c <command>` child of this process, as `os_user`, the agent socket in its
    /// environment when one was given. The privilege drop is resolved in the parent and installed
    /// as `pre_exec` steps, the way the spawn worker starts every session child.
    #[cfg(unix)]
    fn forked_command(&self, command: &str) -> Result<tokio::process::Command, RemoteShellError> {
        use tddy_daemon_kernel::privilege_drop::{
            plan_privilege_change, resolve_target_account, PrivilegeChange,
        };

        let refused = |what: String| {
            RemoteShellError::Spawn(format!(
                "{} cannot run commands as {}: {what}",
                self.of(),
                self.os_user
            ))
        };
        let target = resolve_target_account(&self.os_user).map_err(refused)?;
        let change =
            plan_privilege_change(target.clone()).map_err(|error| refused(error.to_string()))?;
        let mut cmd = tokio::process::Command::new(SH);
        cmd.arg("-c")
            .arg(command)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .env("HOME", &target.home);
        if let Some(socket) = &self.agent_socket {
            cmd.env("SSH_AUTH_SOCK", socket);
        }
        if let PrivilegeChange::Drop(account) = change {
            let (groups, gid, uid) = (account.groups, account.gid, account.uid);
            // SAFETY: runs between fork and exec, so only async-signal-safe calls: the three
            // privilege syscalls over values resolved before the fork.
            unsafe {
                cmd.pre_exec(move || {
                    // SAFETY: `groups` is a live buffer of `len` group ids, which `setgroups`
                    // only reads.
                    if libc::setgroups(setgroups_count(groups.len())?, groups.as_ptr()) != 0 {
                        return Err(io::Error::last_os_error());
                    }
                    // SAFETY: plain syscalls over values resolved before the fork.
                    if libc::setgid(gid) != 0 {
                        return Err(io::Error::last_os_error());
                    }
                    // SAFETY: plain syscalls over values resolved before the fork.
                    if libc::setuid(uid) != 0 {
                        return Err(io::Error::last_os_error());
                    }
                    Ok(())
                });
            }
        }
        Ok(cmd)
    }

    /// The `PATH` a relayed command runs with for a user whose home is `home`:
    /// `<home>/.local/bin`, any configured `spawn_path_extra` from `<home>/.tddy/config.yaml`,
    /// and standard POSIX system directories (`/usr/local/bin:/usr/bin:/bin`).
    #[cfg(unix)]
    pub fn relayed_path_for_home(fs: &dyn tddy_fs_contract::Fs, home: &Path) -> String {
        let mut entries = vec![home.join(".local/bin").display().to_string()];
        if let Some(extra) = tddy_daemon_kernel::user_paths::spawn_path_extra_for_home(fs, home)
            .map(|extra| extra.trim().to_string())
            .filter(|extra| !extra.is_empty())
        {
            entries.push(extra);
        }
        entries.push("/usr/local/bin:/usr/bin:/bin".to_string());
        entries.join(":")
    }

    /// The environment a relayed spawn is given: the OS user's home, `PATH`, and the agent socket
    /// when one was given. The supervisor forces `HOME`/`USER`/`LOGNAME` from the account itself.
    #[cfg(unix)]
    pub fn relayed_env_for_user(&self) -> Result<BTreeMap<String, String>, RemoteShellError> {
        self.relayed_env()
    }

    /// The environment a relayed spawn is given: the OS user's home, `PATH`, and the agent socket
    /// when one was given. The supervisor forces `HOME`/`USER`/`LOGNAME` from the account itself.
    #[cfg(unix)]
    fn relayed_env(&self) -> Result<BTreeMap<String, String>, RemoteShellError> {
        let mut env = BTreeMap::new();
        if let Some(socket) = &self.agent_socket {
            env.insert("SSH_AUTH_SOCK".to_string(), socket.display().to_string());
        }
        let home = resolve_target_account(&self.os_user)
            .map_err(|error| {
                RemoteShellError::Spawn(format!(
                    "{} cannot run commands as {}: {error}",
                    self.of(),
                    self.os_user
                ))
            })?
            .home;
        env.insert(
            "PATH".to_string(),
            Self::relayed_path_for_home(&*self.fs, Path::new(&home)),
        );
        env.insert("HOME".to_string(), home);
        Ok(env)
    }

    /// Ask the supervisor to run `command` as `os_user`, and take the relay streams its stdio
    /// travels on: this process binds private sockets, the supervisor connects to them, and the
    /// child's stdout comes back over one (what is written goes to its stdin) and its stderr over
    /// the other.
    #[cfg(unix)]
    async fn relayed_spawn(
        &self,
        socket_path: &Path,
        command: &str,
    ) -> Result<RelayedChild, RemoteShellError> {
        let relay = bind_private_relay_socket(&self.fs).map_err(|error| {
            RemoteShellError::Spawn(format!("binding the relay socket: {error}"))
        })?;
        let stderr_relay = bind_private_relay_socket(&self.fs).map_err(|error| {
            RemoteShellError::Spawn(format!("binding the relay stderr socket: {error}"))
        })?;
        let client = connect_supervisor(socket_path).await.map_err(|error| {
            RemoteShellError::Spawn(format!(
                "tddy-supervisor at {}: {error:#}",
                socket_path.display()
            ))
        })?;
        let request = SpawnRelayedRequest {
            os_user: self.os_user.clone(),
            tool_path: SH.into(),
            args: vec!["-c".to_string(), command.to_string()],
            env: self.relayed_env()?,
            working_dir: None,
            relay_socket: relay.path.clone(),
            stderr_socket: Some(stderr_relay.path.clone()),
            scope: None,
        };
        let spawned = client.spawn_relayed(request).await.map_err(|error| {
            RemoteShellError::Spawn(format!(
                "tddy-supervisor refused to run {SH} as {}: {error}",
                self.os_user
            ))
        })?;
        let (stream, _) = tokio::time::timeout(RELAY_ACCEPT_DEADLINE, relay.listener.accept())
            .await
            .map_err(|_| {
                RemoteShellError::Spawn(
                    "the supervisor accepted the relayed spawn but never connected to the relay \
                     socket"
                        .to_string(),
                )
            })?
            .map_err(|error| {
                RemoteShellError::Spawn(format!("accepting the supervisor's relay: {error}"))
            })?;
        let (stderr, _) =
            tokio::time::timeout(RELAY_ACCEPT_DEADLINE, stderr_relay.listener.accept())
                .await
                .map_err(|_| {
                    RemoteShellError::Spawn(
                        "the supervisor accepted the relayed spawn but never connected to the \
                         relay stderr socket"
                            .to_string(),
                    )
                })?
                .map_err(|error| {
                    RemoteShellError::Spawn(format!(
                        "accepting the supervisor's relay stderr: {error}"
                    ))
                })?;
        Ok(RelayedChild {
            client,
            pid: spawned.pid,
            stream,
            stderr,
        })
    }

    /// One forked command to its end, within the request's deadline.
    #[cfg(unix)]
    async fn exec_forked(&self, request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        let output: ChildOutput = run_to_end(
            self.forked_command(&request.command)?,
            Path::new(SH),
            request.stdin,
            request.deadline,
            self.of(),
            &request.command,
            &NoLines,
        )
        .await?;
        Ok(ExecOutput {
            status: output.code,
            stdout: output.stdout,
            stderr: output.stderr,
        })
    }

    /// One relayed command to its end: its stdin written and half-closed (`SHUT_WR`, so a child
    /// reading stdin to EOF runs on), its stdout and stderr drained together, and its exit asked
    /// of the supervisor.
    #[cfg(unix)]
    async fn exec_relayed(
        &self,
        socket_path: &Path,
        request: ExecRequest,
    ) -> Result<ExecOutput, RemoteShellError> {
        let RelayedChild {
            client,
            pid,
            stream,
            stderr,
        } = self.relayed_spawn(socket_path, &request.command).await?;
        let work = async {
            let (mut reader, mut writer) = stream.into_split();
            if let Some(bytes) = &request.stdin {
                let _ = writer.write_all(bytes).await;
            }
            let _ = writer.shutdown().await;
            let mut stderr = stderr;
            let mut stdout = Vec::new();
            let mut stderr_bytes = Vec::new();
            let _ = tokio::join!(
                reader.read_to_end(&mut stdout),
                stderr.read_to_end(&mut stderr_bytes),
            );
            // The child's stdout ending is its exit; the supervisor holds the code.
            let status = relayed_exit(&client, pid).await?;
            Ok::<ExecOutput, RemoteShellError>(ExecOutput {
                status,
                stdout,
                stderr: stderr_bytes,
            })
        };
        match tokio::time::timeout(request.deadline, work).await {
            Ok(output) => output,
            Err(_) => {
                let _ = client.stop_session(pid).await;
                Err(RemoteShellError::TimedOut {
                    address: self.of(),
                    after: request.deadline,
                    command: command_head(&request.command),
                })
            }
        }
    }

    /// A relayed streamed command: its stdin and stdout are the relay stream's two halves, its
    /// stderr is the supervisor-relayed stderr stream, and its exit is the supervisor's report.
    #[cfg(unix)]
    async fn streamed_relayed(
        &self,
        socket_path: &Path,
        command: &str,
    ) -> Result<StreamedExec, RemoteShellError> {
        let RelayedChild {
            client,
            pid,
            stream: relay,
            stderr,
        } = self.relayed_spawn(socket_path, command).await?;
        let (reader, writer) = relay.into_split();
        Ok(StreamedExec {
            stdin: Box::new(writer),
            stdout: Box::new(reader),
            stderr: Box::new(stderr),
            exit: StreamedExit::new(async move { relayed_exit(&client, pid).await }),
        })
    }
}

/// The group-count argument `libc::setgroups` takes: a `size_t` on Linux, a `c_int` on the BSDs
/// (macOS among them). A group list outside the BSD `c_int` range is refused rather than wrapped.
#[cfg(unix)]
#[cfg(target_os = "linux")]
fn setgroups_count(len: usize) -> io::Result<libc::size_t> {
    Ok(len)
}

#[cfg(unix)]
#[cfg(not(target_os = "linux"))]
fn setgroups_count(len: usize) -> io::Result<libc::c_int> {
    len.try_into()
        .map_err(|_| io::Error::other("more groups than `setgroups` accepts"))
}

/// The exit of a supervisor-relayed child, asked of the supervisor until it reports one.
#[cfg(unix)]
async fn relayed_exit(client: &SupervisorClient, pid: u32) -> Result<i32, RemoteShellError> {
    loop {
        match client.session_status(pid).await {
            Ok(status) => match status.state {
                SessionState::Exited => return Ok(status.exit_code.unwrap_or(-1)),
                SessionState::Running => tokio::time::sleep(RELAY_EXIT_POLL).await,
            },
            Err(error) => {
                return Err(RemoteShellError::Spawn(format!(
                    "tddy-supervisor would not report the relayed command {pid}: {error}"
                )));
            }
        }
    }
}

/// A supervisor-relayed child: the relay streams and the standing to ask about (and stop) it.
#[cfg(unix)]
struct RelayedChild {
    client: SupervisorClient,
    pid: u32,
    stream: tokio::net::UnixStream,
    stderr: tokio::net::UnixStream,
}

/// A listening socket only this process may hand the supervisor, removed with itself.
#[cfg(unix)]
struct RelaySocket {
    listener: tokio::net::UnixListener,
    path: PathBuf,
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

#[cfg(unix)]
impl Drop for RelaySocket {
    fn drop(&mut self) {
        // The socket is bound on the real disk by `tokio` below, so the port handed to the shell
        // must be the disk the socket is bound on — never a memory one.
        let _ = self.fs.remove_file(&self.path);
    }
}

/// Bind a private relay socket for the supervisor to connect to: in a directory this process
/// owns, owner-only, as `coding_agent_relay` binds the daemon's coding-agent relays. The daemon's
/// own relay directory is what its wiring passes there; until the key loader is wired through it,
/// one is made under the temp directory.
///
/// TODO(agent-key-loader): take the directory from the daemon's wiring (the
/// `RelayEndpoint::socket_dir` the coding-agent relays are given) rather than a per-process temp
/// one.
#[cfg(unix)]
fn bind_private_relay_socket(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
) -> io::Result<RelaySocket> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!("tddy-relay-{}", std::process::id()));
    fs.create_dir_all_with_mode(&dir, 0o700)?;
    let path = dir.join(format!(
        "r{}-{}.sock",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    if path.as_os_str().len() > MAX_SOCKET_PATH {
        return Err(io::Error::other(
            "the relay socket path is longer than a unix socket path may be",
        ));
    }
    Ok(RelaySocket {
        listener: tokio::net::UnixListener::bind(&path)?,
        path,
        fs: std::sync::Arc::clone(fs),
    })
}

/// A transport that observes nothing: what a plain [`RemoteShell::exec`] observes with.
struct NoLines;

impl ExecObserver for NoLines {
    fn stderr_line(&self, _line: &str) {}
}

impl OsUserShell {
    /// Whether commands run locally rather than through the backend: always without a
    /// supervisor, and under one too when `os_user` is this process's own user — no
    /// privilege is needed to become oneself, so brokering it only adds a failure mode
    /// (the supervisor socket's permissions) to a command this process may simply run.
    /// Any other user relays to the supervisor, which becomes that user itself: this
    /// process's own inability to switch users is no refusal.
    #[cfg(unix)]
    fn runs_locally(&self) -> Result<bool, RemoteShellError> {
        match &self.backend {
            SpawnBackendChoice::ForkedWorker => Ok(true),
            SpawnBackendChoice::Supervisor { .. } => {
                let refused = |what: String| {
                    RemoteShellError::Spawn(format!(
                        "{} cannot run commands as {}: {what}",
                        self.of(),
                        self.os_user
                    ))
                };
                let target =
                    resolve_target_account(&self.os_user).map_err(|e| refused(e.to_string()))?;
                Ok(target.is_this_process())
            }
        }
    }
}

#[async_trait]
impl RemoteShell for OsUserShell {
    /// `os-user:<name>`.
    fn address(&self) -> ShellAddress {
        self.of()
    }

    async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        #[cfg(unix)]
        if self.runs_locally()? {
            return self.exec_forked(request).await;
        }
        match &self.backend {
            SpawnBackendChoice::ForkedWorker => self.exec_forked(request).await,
            SpawnBackendChoice::Supervisor { socket_path } => {
                self.exec_relayed(socket_path, request).await
            }
        }
    }

    async fn exec_streamed(&self, command: &str) -> Result<StreamedExec, RemoteShellError> {
        #[cfg(unix)]
        if self.runs_locally()? {
            return self.streamed_forked(command).await;
        }
        match &self.backend {
            SpawnBackendChoice::ForkedWorker => self.streamed_forked(command).await,
            SpawnBackendChoice::Supervisor { socket_path } => {
                self.streamed_relayed(socket_path, command).await
            }
        }
    }

    /// The local PTY command line that is `command`'s terminal as `os_user`: `sudo` runs
    /// `/bin/sh -c <command>` as that user, and the agent socket rides the PTY's environment.
    ///
    /// TODO(agent-key-loader): a PTY runner cannot setuid through argv, so `sudo` is the argv-level
    /// stand-in; the terminal work that first drives a host session's PTY through this decides the
    /// real mechanism.
    fn interactive(&self, command: &str) -> InteractiveCommand {
        let mut env = Vec::new();
        if let Some(socket) = &self.agent_socket {
            env.push((
                OsString::from("SSH_AUTH_SOCK"),
                socket.as_os_str().to_os_string(),
            ));
        }
        InteractiveCommand {
            argv: vec![
                OsString::from("sudo"),
                OsString::from("-u"),
                OsString::from(&self.os_user),
                OsString::from("--"),
                OsString::from(SH),
                OsString::from("-c"),
                OsString::from(command),
            ],
            env,
            exit: InteractiveExit::ClientStatus,
        }
    }
}

#[cfg(unix)]
impl OsUserShell {
    /// A forked streamed command: the child's own three pipes.
    #[cfg(unix)]
    async fn streamed_forked(&self, command: &str) -> Result<StreamedExec, RemoteShellError> {
        stream(self.forked_command(command)?, Path::new(SH))
    }
}

#[cfg(not(unix))]
impl OsUserShell {
    #[cfg(not(unix))]
    async fn exec_forked(&self, _request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        Err(RemoteShellError::Spawn(
            "commands as another OS user are only supported on Unix".to_string(),
        ))
    }

    #[cfg(not(unix))]
    async fn exec_relayed(
        &self,
        _socket_path: &Path,
        _request: ExecRequest,
    ) -> Result<ExecOutput, RemoteShellError> {
        Err(RemoteShellError::Spawn(
            "commands as another OS user are only supported on Unix".to_string(),
        ))
    }

    #[cfg(not(unix))]
    async fn streamed_forked(&self, _command: &str) -> Result<StreamedExec, RemoteShellError> {
        Err(RemoteShellError::Spawn(
            "commands as another OS user are only supported on Unix".to_string(),
        ))
    }

    #[cfg(not(unix))]
    async fn streamed_relayed(
        &self,
        _socket_path: &Path,
        _command: &str,
    ) -> Result<StreamedExec, RemoteShellError> {
        Err(RemoteShellError::Spawn(
            "commands as another OS user are only supported on Unix".to_string(),
        ))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "linux")]
    fn passes_a_group_list_length_through_as_the_count_setgroups_takes() {
        // Given
        let len = 2;

        // When
        let count = setgroups_count(len);

        // Then
        assert_eq!(
            count.expect("a small group list is always accepted"),
            len,
            "the count setgroups takes on Linux is the group list length itself"
        );
    }

    #[test]
    #[cfg(not(target_os = "linux"))]
    fn converts_a_small_group_list_length_to_the_c_int_setgroups_takes() {
        // Given
        let len = 2;

        // When
        let count = setgroups_count(len);

        // Then
        assert_eq!(
            count.expect("a small group list is always accepted"),
            len as libc::c_int,
            "the count setgroups takes on the BSDs is the group list length as a c_int"
        );
    }

    #[test]
    #[cfg(not(target_os = "linux"))]
    fn refuses_a_group_list_length_outside_the_c_int_range() {
        // Given
        let len = libc::c_int::MAX as usize + 1;

        // When
        let count = setgroups_count(len);

        // Then
        assert!(
            count.is_err(),
            "expected a group list outside `c_int`'s range to be refused, got {count:?}"
        );
    }

    #[test]
    fn relayed_path_for_home_prepends_local_bin_and_includes_standard_dirs() {
        // Given a target user's home directory
        let home = Path::new("/home/mantas");

        // When computing the relayed PATH for that home
        let path = OsUserShell::relayed_path_for_home(&tddy_fs_testing::DiskFs, home);

        // Then `<home>/.local/bin` leads and `/usr/local/bin:/usr/bin:/bin` are included
        let entries: Vec<&str> = path.split(':').collect();
        assert_eq!(
            entries.first().copied(),
            Some("/home/mantas/.local/bin"),
            "expected `~/.local/bin` first in PATH `{path}`"
        );
        assert!(
            entries.contains(&"/usr/bin") && entries.contains(&"/bin"),
            "expected standard POSIX dirs in PATH `{path}`"
        );
    }
}
