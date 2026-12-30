//! Signal delivery for supervised user processes:
//! - Supervisor-spawned PTY mains route through `tddy-supervisor` (`SignalSession` / `StopSession`).
//! - Cross-user tmux pane processes (owned by `os_user`'s tmux server, not the supervisor's session
//!   table) route through `OsUserShell` (`kill -s <SIG> <pid>`).
//! - Same-user and unsupervised processes continue using in-process `libc::kill`, with `EPERM` from
//!   `kill(pid, 0)` treated as alive (`tddy_session_activity::session_reader::is_pid_alive`).

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use tddy_cli_sessions::process_start::{process_start, ProcessStart};
use tddy_remote_shell::{ExecRequest, RemoteShell};
use tddy_rpc::Status;
use tddy_session_split::service_util::supervised_shell_for_user;
use tddy_spawn::supervisor_client::{
    signal_supervised_session, stop_supervised_session, SupervisedSignalOutcome,
};

/// Port over `tddy-supervisor`'s `SignalSession` RPC so delivery semantics can be tested in-memory.
#[async_trait]
pub trait SupervisedSignalClient: Send + Sync {
    async fn signal_session(
        &self,
        pid: u32,
        signal: i32,
    ) -> Result<SupervisedSignalOutcome, String>;
}

struct SocketSupervisorSignalClient {
    socket_path: PathBuf,
}

#[async_trait]
impl SupervisedSignalClient for SocketSupervisorSignalClient {
    async fn signal_session(
        &self,
        pid: u32,
        signal: i32,
    ) -> Result<SupervisedSignalOutcome, String> {
        signal_supervised_session(&self.socket_path, pid, signal)
            .await
            .map_err(|e| format!("{e:#}"))
    }
}

/// Deliver `os_signal` to a supervisor-managed `pid` through `client`.
///
/// Maps `AlreadyExited` to `FAILED_PRECONDITION` (`"process is not alive"`) and fails closed on
/// supervisor transport or policy errors (never silently falling back to in-process `libc::kill`).
pub async fn deliver_supervised_signal_with(
    client: &dyn SupervisedSignalClient,
    pid: u32,
    session_id: &str,
    os_signal: i32,
) -> Result<String, Status> {
    log::info!(
        "SignalSession: sending signal {} to supervised pid={} session={}",
        os_signal,
        pid,
        session_id
    );
    match client.signal_session(pid, os_signal).await {
        Ok(SupervisedSignalOutcome::Delivered) => Ok(format!(
            "signal {os_signal} sent to pid {pid} via supervisor"
        )),
        Ok(SupervisedSignalOutcome::AlreadyExited) => {
            log::debug!("SignalSession: supervised pid={} is not alive", pid);
            Err(Status::failed_precondition("process is not alive"))
        }
        Err(error) => {
            log::error!(
                "SignalSession: supervisor signal_session({}, {}) failed: {}",
                pid,
                os_signal,
                error
            );
            Err(Status::internal(format!("failed to send signal: {error}")))
        }
    }
}

/// Deliver `os_signal` to a supervisor-managed `pid` over `socket_path`.
pub async fn deliver_supervised_signal(
    socket_path: &Path,
    pid: u32,
    session_id: &str,
    os_signal: i32,
) -> Result<String, Status> {
    let client = SocketSupervisorSignalClient {
        socket_path: socket_path.to_path_buf(),
    };
    deliver_supervised_signal_with(&client, pid, session_id, os_signal).await
}

/// Force-kill a supervisor-managed `pid` (and stop its process group) through `socket_path`.
pub async fn kill_supervised_pid(socket_path: &Path, pid: u32, session_id: &str) -> bool {
    let delivered = match signal_supervised_session(socket_path, pid, libc::SIGKILL).await {
        Ok(SupervisedSignalOutcome::Delivered) => true,
        Ok(SupervisedSignalOutcome::AlreadyExited) => false,
        Err(error) => {
            log::warn!(
                "terminate_session: supervisor SIGKILL pid={pid} for {session_id} failed: {error:#}"
            );
            false
        }
    };
    // Also invoke StopSession so any process-group descendants are reaped by the supervisor.
    if let Err(error) = stop_supervised_session(socket_path, pid).await {
        log::debug!(
            "terminate_session: supervisor stop_session pid={pid} for {session_id}: {error:#}"
        );
    }
    delivered
}

/// POSIX signal name for `kill -s <name>` (falls back to numeric for non-standard signals).
fn posix_signal_name(signal: i32) -> String {
    match signal {
        libc::SIGINT => "INT".to_string(),
        libc::SIGTERM => "TERM".to_string(),
        libc::SIGKILL => "KILL".to_string(),
        libc::SIGHUP => "HUP".to_string(),
        other => other.to_string(),
    }
}

/// Send `signal` to `pid` through `shell` (`kill -s <SIG> <pid>`). Returns whether the shell
/// command succeeded (exit status 0).
pub async fn signal_user_process_via_shell(shell: &dyn RemoteShell, pid: u32, signal: i32) -> bool {
    let sig_name = posix_signal_name(signal);
    let command = format!("kill -s {sig_name} {pid}");
    match shell.exec(ExecRequest::new(command)).await {
        Ok(out) if out.status == 0 => true,
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            log::warn!(
                "kill -s {sig_name} {pid} via user shell exited {}: {}",
                out.status,
                stderr.trim()
            );
            false
        }
        Err(error) => {
            log::warn!("kill -s {sig_name} {pid} via user shell failed: {error}");
            false
        }
    }
}

/// Send `signal` to `pid` through `shell` only while `pid` still names the process that started
/// at `start`.
pub async fn signal_user_process_if_still_via_shell(
    shell: &dyn RemoteShell,
    pid: u32,
    start: ProcessStart,
    signal: i32,
) -> bool {
    if process_start(pid) != Some(start) {
        return false;
    }
    signal_user_process_via_shell(shell, pid, signal).await
}

/// Send `signal` to a user-owned process (e.g. a local tmux pane process): routes through
/// `OsUserShell` on a supervised cross-user host, or in-process `libc::kill` otherwise.
pub async fn signal_user_process(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    os_user: &str,
    pid: u32,
    signal: i32,
) -> bool {
    if let Some(shell) = supervised_shell_for_user(fs, os_user) {
        return signal_user_process_via_shell(shell.as_ref(), pid, signal).await;
    }
    #[cfg(unix)]
    {
        if !tddy_session_activity::session_reader::is_pid_alive(pid) {
            return false;
        }
        if unsafe { libc::kill(pid as libc::pid_t, signal) } != 0 {
            log::warn!(
                "kill({pid}, {signal}) for {os_user} failed: {}",
                std::io::Error::last_os_error()
            );
            return false;
        }
        true
    }
    #[cfg(not(unix))]
    {
        let _ = (os_user, pid, signal);
        false
    }
}

/// Send `signal` to `pid` for `os_user` only while `pid` still names the process that started at
/// `start`: routes through `OsUserShell` on a supervised cross-user host, or in-process
/// `libc::kill` otherwise.
pub async fn signal_user_process_if_still(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    os_user: &str,
    pid: u32,
    start: ProcessStart,
    signal: i32,
) -> bool {
    if let Some(shell) = supervised_shell_for_user(fs, os_user) {
        return signal_user_process_if_still_via_shell(shell.as_ref(), pid, start, signal).await;
    }
    if process_start(pid) != Some(start) {
        return false;
    }
    #[cfg(unix)]
    {
        if unsafe { libc::kill(pid as libc::pid_t, signal) } != 0 {
            log::warn!(
                "kill({pid}, {signal}) of a deleted tmux session's agent failed: {}",
                std::io::Error::last_os_error()
            );
            return false;
        }
        true
    }
    #[cfg(not(unix))]
    {
        let _ = (os_user, pid, start, signal);
        false
    }
}

/// Send `SIGKILL` to a [`crate::stop_target::StopTarget::Process`] according to its role, returning
/// the log lines describing what was signalled.
pub(crate) async fn kill_process_target(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    session_id: &str,
    pid: u32,
    role: &crate::stop_target::ProcessRole,
) -> Vec<String> {
    use crate::stop_target::{group_to_kill, ProcessRole};

    let mut lines = Vec::new();
    match role {
        ProcessRole::SupervisedPtyMain { socket_path } => {
            if kill_supervised_pid(socket_path, pid, session_id).await {
                lines.push(format!("{session_id}: SIGKILL {pid}"));
            }
        }
        ProcessRole::TmuxPane { os_user, .. } => {
            if signal_user_process(fs, os_user, pid, libc::SIGKILL).await {
                lines.push(format!("{session_id}: SIGKILL {pid}"));
            }
        }
        ProcessRole::PtyMain | ProcessRole::SandboxRunner => {
            let daemon_pgid = unsafe { libc::getpgid(0) };
            let agent_pgid = unsafe { libc::getpgid(pid as libc::pid_t) };
            let group = (agent_pgid > 0)
                .then(|| group_to_kill(pid, agent_pgid, daemon_pgid))
                .flatten();
            if tddy_session_activity::session_reader::is_pid_alive(pid) {
                unsafe {
                    libc::kill(pid as libc::pid_t, libc::SIGKILL);
                }
                lines.push(format!("{session_id}: SIGKILL {pid}"));
            }
            if let Some(pgid) = group {
                if unsafe { libc::killpg(pgid, libc::SIGKILL) } == 0 {
                    lines.push(format!("{session_id}: SIGKILL group {pgid}"));
                }
            }
        }
    }
    lines
}
