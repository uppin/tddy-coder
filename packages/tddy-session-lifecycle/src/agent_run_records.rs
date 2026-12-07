//! A session's agent run, written to its directory from the CLI manager's announcements
//! (`#live-truth` 1/5, docs/ft/daemon/1-WIP/PRD-2026-12-07-agent-run-record.md).
//!
//! Each main agent start writes `running`; each end the agent or a person caused writes `ended`
//! with its outcome. An end the daemon's own shutdown caused ([`AgentEndCause::Shutdown`](tddy_cli_sessions::cli_session_manager::AgentEndCause::Shutdown)) writes
//! nothing, so a session running when the daemon stopped still reads `running` to the next one.
//! The session directory is `<sessions base of its OS user>/sessions/<id>`.

use tddy_cli_sessions::cli_session_manager::{AgentEnd, AgentStart};
use tddy_daemon_kernel::SessionsBaseResolver;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;

/// Write every announced start and end of `starts` / `ends` to the session's run record, until
/// both channels close. A start or end whose OS user has no sessions base is logged and dropped.
/// `daemon_os_user` owns the announcements that name no OS user.
pub fn record_agent_runs(
    starts: broadcast::Receiver<AgentStart>,
    ends: broadcast::Receiver<AgentEnd>,
    sessions_base_for: SessionsBaseResolver,
    daemon_os_user: String,
) -> JoinHandle<()> {
    // TODO(agent-run-record): implement
    tokio::spawn(async move {
        let _ = (starts, ends, sessions_base_for, daemon_os_user);
    })
}
