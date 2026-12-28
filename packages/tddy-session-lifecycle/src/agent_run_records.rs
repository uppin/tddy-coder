//! A session's agent run, written to its directory from the CLI manager's announcements
//! (`#live-truth` 1/5, docs/ft/daemon/1-WIP/PRD-2026-12-07-agent-run-record.md).
//!
//! Each main agent start writes `running`; each end the agent or a person caused writes `ended`
//! with its outcome. An end the daemon's own shutdown caused ([`AgentEndCause::Shutdown`](tddy_cli_sessions::cli_session_manager::AgentEndCause::Shutdown)) writes
//! nothing, so a session running when the daemon stopped still reads `running` to the next one.
//! The session directory is `<sessions base of its OS user>/sessions/<id>`.

use std::path::PathBuf;

use tddy_cli_sessions::cli_session_manager::{AgentEnd, AgentEndCause, AgentStart};
use tddy_core::{
    agent_run_record::{record_agent_ended_on, record_agent_running_on},
    unified_session_dir_path,
};
use tddy_daemon_kernel::SessionsBaseResolver;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;

/// Write every announced start and end of `starts` / `ends` to the session's run record, until
/// both channels close. A start or end whose OS user has no sessions base is logged and dropped.
/// `daemon_os_user` owns the announcements that name no OS user.
pub fn record_agent_runs(
    starts: broadcast::Receiver<AgentStart>,
    ends: broadcast::Receiver<AgentEnd>,
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sessions_base_for: SessionsBaseResolver,
    daemon_os_user: String,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut starts = starts;
        let mut ends = ends;
        loop {
            tokio::select! {
                start = starts.recv() => match start {
                    Ok(start) => {
                        record_running(&fs, &sessions_base_for, &daemon_os_user, &start);
                    }
                    Err(broadcast::error::RecvError::Lagged(missed)) => log_missed_starts(missed),
                    Err(broadcast::error::RecvError::Closed) => {
                        // The manager is gone; its last ends are still worth recording.
                        while let Ok(end) = ends.recv().await {
                            record_end(&fs, &sessions_base_for, &daemon_os_user, &end);
                        }
                        return;
                    }
                },
                end = ends.recv() => match end {
                    Ok(end) => {
                        record_end(&fs, &sessions_base_for, &daemon_os_user, &end);
                    }
                    Err(broadcast::error::RecvError::Lagged(missed)) => log_missed_ends(missed),
                    Err(broadcast::error::RecvError::Closed) => {
                        // The manager is gone; its last starts are still worth recording.
                        while let Ok(start) = starts.recv().await {
                            record_running(&fs, &sessions_base_for, &daemon_os_user, &start);
                        }
                        return;
                    }
                },
            }
        }
    })
}

/// `start`'s session directory under the sessions base of the OS user it names — the daemon's
/// own when it names none.
fn session_dir_of(
    sessions_base_for: &SessionsBaseResolver,
    daemon_os_user: &str,
    os_user: Option<&str>,
    session_id: &str,
) -> Option<PathBuf> {
    let os_user = os_user.unwrap_or(daemon_os_user);
    let sessions_base = sessions_base_for(os_user)?;
    Some(unified_session_dir_path(&sessions_base, session_id))
}

fn record_running(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sessions_base_for: &SessionsBaseResolver,
    daemon_os_user: &str,
    start: &AgentStart,
) {
    let Some(session_dir) = session_dir_of(
        sessions_base_for,
        daemon_os_user,
        start.os_user.as_deref(),
        &start.session_id,
    ) else {
        log::warn!(
            "the agent of session {} started for an OS user with no sessions base: its run is not recorded",
            start.session_id
        );
        return;
    };
    if let Err(error) = record_agent_running_on(&**fs, &session_dir) {
        log::warn!(
            "the run of session {} could not be recorded in {}: {error}",
            start.session_id,
            session_dir.display()
        );
    }
}

fn record_end(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sessions_base_for: &SessionsBaseResolver,
    daemon_os_user: &str,
    end: &AgentEnd,
) {
    // The daemon's own shutdown is not the run's end: the next daemon reactivates the session.
    if end.cause == AgentEndCause::Shutdown {
        return;
    }
    let Some(session_dir) = session_dir_of(
        sessions_base_for,
        daemon_os_user,
        end.os_user.as_deref(),
        &end.session_id,
    ) else {
        log::warn!(
            "the agent of session {} ended for an OS user with no sessions base: its end is not recorded",
            end.session_id
        );
        return;
    };
    if let Err(error) = record_agent_ended_on(&**fs, &session_dir, &end.outcome) {
        log::warn!(
            "the end of session {} could not be recorded in {}: {error}",
            end.session_id,
            session_dir.display()
        );
    }
}

fn log_missed_starts(missed: u64) {
    log::warn!("the run-record forwarder missed {missed} agent starts while lagging");
}

fn log_missed_ends(missed: u64) {
    log::warn!("the run-record forwarder missed {missed} agent ends while lagging");
}
