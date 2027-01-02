//! What a session stop signals (`#hard-stop` 1/5): the process the daemon holds for the session's
//! agent, identified by its pid **and** when it started, so a pid the OS has since reissued is
//! never signalled.
//!
//! The PTY main's child, the sandbox runner and a local tmux run's pane process are signalled as
//! processes. A direct ssh/coder run's held main is its local client, a PTY main like any other. A
//! tool session's process tab is signalled through the holder of its child — the forked worker or
//! the supervisor — never by pid.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-terminate-task.md

use std::path::{Path, PathBuf};

use tddy_cli_sessions::process_start::{process_start, ProcessStart};
use tddy_rpc::Status;

/// Which of a session's held processes a [`StopTarget::Process`] is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessRole {
    /// The main terminal's PTY child: the agent itself, or a direct ssh/coder client.
    PtyMain,
    /// A main terminal's PTY child spawned by `tddy-supervisor` (`SpawnPty`), signalled through
    /// the supervisor's socket rather than in-process `libc::kill`.
    SupervisedPtyMain { socket_path: PathBuf },
    /// The session's sandbox runner.
    SandboxRunner,
    /// A local tmux run's pane process. Its tmux session `tmux_session` (as `os_user`) is killed
    /// before the pane process is signalled.
    TmuxPane {
        os_user: String,
        tmux_session: String,
    },
}

/// What a session stop signals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopTarget {
    /// A process the daemon holds for the session, signalled only while `pid` still names the
    /// process that started at `start`.
    Process {
        pid: u32,
        start: ProcessStart,
        role: ProcessRole,
    },
    /// A tool session's process tab, signalled through its child's holder.
    ProcessTab { session_id: String },
}

impl StopTarget {
    /// The target of a stop of `session_id`, in the order [`Self::resolve`] dispatches: its
    /// process tab, its local tmux run's pane (with the start its roster recorded,
    /// [`tddy_core::tab_roster::START_PROPERTY`]), its sandbox runner, its main PTY child — read
    /// with each pid's start, so a reused pid is never signalled. `None` when nothing is held:
    /// the agent has already ended.
    ///
    /// A tmux run on a target is not a local target: its agent runs on its target, and its
    /// tmux session is ended there, not by this task — so it resolves to `None` here.
    pub async fn resolve(
        fs: &dyn tddy_fs_contract::Fs,
        cli: &tddy_cli_sessions::cli_session_manager::CliSessionManager,
        sandboxes: &tddy_daemon_sandbox::sandbox_session::SandboxSessionManager,
        os_user: &str,
        session_dir: &Path,
        session_id: &str,
    ) -> Result<Option<StopTarget>, Status> {
        let metadata = tddy_core::read_session_metadata_on(fs, session_dir)
            .map_err(|_| Status::not_found("session not found"))?;
        // A tool session's `tddy-coder` is held by its spawn backend as a process tab: it is
        // signalled through that tab, never through a pid.
        if cli.process_tab(session_id).await.is_some() {
            return Ok(Some(StopTarget::ProcessTab {
                session_id: session_id.to_string(),
            }));
        }
        if metadata.target.is_none() {
            if let Some(tmux_session) = metadata.tmux_session {
                // Its tmux session is already gone: nothing is running.
                let Some(target) = local_tmux_target(fs, os_user, session_dir, &tmux_session).await
                else {
                    return Ok(None);
                };
                return Ok(Some(target));
            }
        }
        if let Some(sandbox) = sandboxes.get(session_id).await {
            if let Some(pid) = sandbox.runner_pid() {
                if let Some(start) = process_start(pid) {
                    return Ok(Some(StopTarget::Process {
                        pid,
                        start,
                        role: ProcessRole::SandboxRunner,
                    }));
                }
            }
        }
        // The main terminal's child: the agent itself, or a direct ssh/coder client — a PTY
        // child either way, whose pid is what `SignalSession` reaches today.
        if let Some(main) = cli.get(session_id).await {
            let pid = main.pid;
            if let Some(start) = process_start(pid) {
                let role = match main.supervisor_socket.clone() {
                    Some(socket_path) => ProcessRole::SupervisedPtyMain { socket_path },
                    None => ProcessRole::PtyMain,
                };
                return Ok(Some(StopTarget::Process { pid, start, role }));
            }
        }
        Ok(None)
    }

    /// Whether the target is still running: the pid still names the process that started at
    /// `start`, or the process tab is still held.
    pub async fn is_running(
        &self,
        cli: &tddy_cli_sessions::cli_session_manager::CliSessionManager,
    ) -> bool {
        match self {
            StopTarget::Process { pid, start, .. } => {
                process_start(*pid).is_some_and(|now| now == *start)
            }
            StopTarget::ProcessTab { session_id } => cli.process_tab(session_id).await.is_some(),
        }
    }
}

/// The local tmux run's pane as a [`StopTarget`]: its pane pid, read now, with the start the
/// session's roster recorded — a pane whose start differs is not this session's agent, and is
/// never signalled. `None` when the tmux session has no pane to signal.
async fn local_tmux_target(
    fs: &dyn tddy_fs_contract::Fs,
    os_user: &str,
    session_dir: &Path,
    tmux_session: &str,
) -> Option<StopTarget> {
    let recorded = crate::tmux_main_roster::recorded_tmux_main_start(fs, session_dir)
        .ok()
        .flatten();
    let (user, session) = (os_user.to_string(), tmux_session.to_string());
    let pane = tokio::task::spawn_blocking(move || {
        tddy_cli_sessions::tmux::pane_pid_and_start(&user, &session)
    })
    .await
    .ok()?;
    match pane {
        Ok((pid, read_before_the_kill)) => Some(StopTarget::Process {
            pid,
            start: recorded.unwrap_or(read_before_the_kill),
            role: ProcessRole::TmuxPane {
                os_user: os_user.to_string(),
                tmux_session: tmux_session.to_string(),
            },
        }),
        // No pane to read: the tmux session is gone, or holds no process — nothing to signal.
        Err(error) => {
            log::debug!("stop of {tmux_session:?} has no pane process to signal: {error}");
            None
        }
    }
}

/// The process group a stop's SIGKILL also reaches: the agent's own group, when it leads one —
/// `agent_pgid == agent_pid`, which `portable_pty` makes every PTY child — and that group is not
/// the daemon's (`daemon_pgid`). `None` otherwise: only the pid is killed.
#[must_use]
pub fn group_to_kill(agent_pid: u32, agent_pgid: i32, daemon_pgid: i32) -> Option<i32> {
    (agent_pgid == agent_pid as i32 && agent_pgid != daemon_pgid).then_some(agent_pgid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_that_leads_its_own_group_has_that_group_killed() {
        // Given an agent that leads group 4242, and a daemon in group 100
        // Then the SIGKILL reaches group 4242
        assert_eq!(group_to_kill(4242, 4242, 100), Some(4242));
    }

    #[test]
    fn an_agent_in_another_processs_group_has_only_its_pid_killed() {
        // Given an agent in group 4000, which it does not lead
        // Then no group is killed
        assert_eq!(group_to_kill(4242, 4000, 100), None);
    }

    #[test]
    fn the_daemons_own_group_is_never_killed() {
        // Given an agent whose group is the daemon's own (it leads it: the daemon spawned it
        // without a new group, and it became the leader after the daemon's leader exited)
        // Then no group is killed — killing it would kill the daemon
        assert_eq!(group_to_kill(4242, 4242, 4242), None);
    }

    fn this_process_started_at(start: ProcessStart) -> StopTarget {
        StopTarget::Process {
            pid: std::process::id(),
            start,
            role: ProcessRole::PtyMain,
        }
    }

    #[tokio::test]
    async fn a_pid_that_still_names_the_process_that_started_then_is_running() {
        // Given a target naming this test process with its own start
        let cli = tddy_cli_sessions::cli_session_manager::CliSessionManager::new(
            tddy_fs_testing::disk_fs(),
        )
        .with_pty_spawner(tddy_pty_testing::a_pty_spawner());
        let start = tddy_cli_sessions::process_start::process_start(std::process::id())
            .expect("this process has a start");

        // Then it reads as running
        assert!(this_process_started_at(start).is_running(&cli).await);
    }

    #[tokio::test]
    async fn a_pid_whose_start_time_changed_is_never_running() {
        // Given a target naming this test process's pid, but a start long before it — a pid the
        // OS has since reissued
        let cli = tddy_cli_sessions::cli_session_manager::CliSessionManager::new(
            tddy_fs_testing::disk_fs(),
        )
        .with_pty_spawner(tddy_pty_testing::a_pty_spawner());
        let reissued = this_process_started_at(ProcessStart::from_epoch_secs(1));

        // Then it does not read as running, so nothing signals it
        assert!(!reissued.is_running(&cli).await);
    }
}
