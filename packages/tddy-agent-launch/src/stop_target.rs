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

use std::path::Path;

use tddy_cli_sessions::process_start::ProcessStart;
use tddy_rpc::Status;

/// Which of a session's held processes a [`StopTarget::Process`] is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessRole {
    /// The main terminal's PTY child: the agent itself, or a direct ssh/coder client.
    PtyMain,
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
    /// The target of a stop of `session_id`: its process tab, its main PTY child, its sandbox
    /// runner, or its local tmux run's pane — whichever the daemon holds — read with its start.
    /// `None` when nothing is held: the agent has already ended.
    pub async fn resolve(
        cli: &tddy_cli_sessions::cli_session_manager::CliSessionManager,
        sandboxes: &tddy_daemon_sandbox::sandbox_session::SandboxSessionManager,
        session_dir: &Path,
        session_id: &str,
    ) -> Result<Option<StopTarget>, Status> {
        // TODO(terminate-task): implement
        let _ = (cli, sandboxes, session_dir, session_id);
        todo!("StopTarget::resolve")
    }

    /// Whether the target is still running: the pid still names the process that started at
    /// `start`, or the process tab is still held.
    pub async fn is_running(
        &self,
        cli: &tddy_cli_sessions::cli_session_manager::CliSessionManager,
    ) -> bool {
        // TODO(terminate-task): implement
        let _ = cli;
        todo!("StopTarget::is_running")
    }
}

/// The process group a stop's SIGKILL also reaches: the agent's own group, when it leads one —
/// `agent_pgid == agent_pid`, which `portable_pty` makes every PTY child — and that group is not
/// the daemon's (`daemon_pgid`). `None` otherwise: only the pid is killed.
#[must_use]
pub fn group_to_kill(agent_pid: u32, agent_pgid: i32, daemon_pgid: i32) -> Option<i32> {
    // TODO(terminate-task): implement
    let _ = (agent_pid, agent_pgid, daemon_pgid);
    todo!("group_to_kill")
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
        let cli = tddy_cli_sessions::cli_session_manager::CliSessionManager::new();
        let start = tddy_cli_sessions::process_start::process_start(std::process::id())
            .expect("this process has a start");

        // Then it reads as running
        assert!(this_process_started_at(start).is_running(&cli).await);
    }

    #[tokio::test]
    async fn a_pid_whose_start_time_changed_is_never_running() {
        // Given a target naming this test process's pid, but a start long before it — a pid the
        // OS has since reissued
        let cli = tddy_cli_sessions::cli_session_manager::CliSessionManager::new();
        let reissued = this_process_started_at(ProcessStart::from_epoch_secs(1));

        // Then it does not read as running, so nothing signals it
        assert!(!reissued.is_running(&cli).await);
    }
}
