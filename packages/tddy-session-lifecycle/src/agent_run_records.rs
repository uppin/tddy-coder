//! A session's agent run, written to its directory from the CLI manager's announcements
//! (`#live-truth` 1/5, docs/ft/daemon/1-WIP/PRD-2026-12-07-agent-run-record.md).
//!
//! Each main agent start writes `running`; each end the agent or a person caused writes `ended`
//! with its outcome. An end the daemon's own shutdown caused ([`AgentEndCause::Shutdown`](tddy_cli_sessions::cli_session_manager::AgentEndCause::Shutdown)) writes
//! nothing, so a session running when the daemon stopped still reads `running` to the next one.
//! The session directory is `<sessions base of its OS user>/sessions/<id>`.
//!
//! # Order
//!
//! Starts and ends arrive on two channels, sent by different tasks, so arrival order says nothing.
//! Each carries a number from the manager's one sequence (`seq`), and per session:
//!
//! - a start or end is applied when its number is greater than the last applied one;
//! - on an equal number an end wins: it is applied over a start, and a start never over an end;
//! - anything older is dropped.
//!
//! A start's number is reserved before its process exists, so every end of that run is greater.
//! The last applied numbers are held in memory: a restarted daemon's announcements all follow the
//! previous daemon's. The times in the record are for display, never for ordering.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use tddy_cli_sessions::cli_session_manager::{AgentEnd, AgentEndCause, AgentStart};
use tddy_core::{
    agent_run_record::{record_agent_ended_on, record_agent_running_on, stamp_agent_stop_time_on},
    unified_session_dir_path,
};
use tddy_daemon_kernel::SessionsBaseResolver;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;

/// Write every announced start and end of `starts` / `ends` to the session's run record, in the
/// order described above, until both channels close. A start or end whose OS user has no sessions
/// base is logged and dropped. `daemon_os_user` owns the announcements that name no OS user.
pub fn record_agent_runs(
    starts: broadcast::Receiver<AgentStart>,
    ends: broadcast::Receiver<AgentEnd>,
    fs: Arc<dyn tddy_fs_contract::Fs>,
    sessions_base_for: SessionsBaseResolver,
    daemon_os_user: String,
) -> JoinHandle<()> {
    let mut recorder = RunRecorder {
        fs,
        sessions_base_for,
        daemon_os_user,
        applied: HashMap::new(),
    };
    tokio::spawn(async move {
        let mut starts = starts;
        let mut ends = ends;
        loop {
            tokio::select! {
                start = starts.recv() => match start {
                    Ok(start) => recorder.record_running(&start),
                    Err(broadcast::error::RecvError::Lagged(missed)) => log_missed_starts(missed),
                    Err(broadcast::error::RecvError::Closed) => {
                        // The manager is gone; its last ends are still worth recording.
                        while let Ok(end) = ends.recv().await {
                            recorder.record_end(&end);
                        }
                        return;
                    }
                },
                end = ends.recv() => match end {
                    Ok(end) => recorder.record_end(&end),
                    Err(broadcast::error::RecvError::Lagged(missed)) => log_missed_ends(missed),
                    Err(broadcast::error::RecvError::Closed) => {
                        // The manager is gone; its last starts are still worth recording.
                        while let Ok(start) = starts.recv().await {
                            recorder.record_running(&start);
                        }
                        return;
                    }
                },
            }
        }
    })
}

/// Which of a run's two announcements one is; an end ranks above a start of the same number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Announced {
    Start,
    End,
}

/// What writing the records needs, and how far each session's announcements have been applied.
struct RunRecorder {
    fs: Arc<dyn tddy_fs_contract::Fs>,
    sessions_base_for: SessionsBaseResolver,
    daemon_os_user: String,
    applied: HashMap<String, (u64, Announced)>,
}

impl RunRecorder {
    /// Whether an announcement comes after the last one applied to its session, which it then
    /// becomes.
    fn advances(&mut self, session_id: &str, announcement: (u64, Announced)) -> bool {
        let advances = self
            .applied
            .get(session_id)
            .is_none_or(|last| announcement > *last);
        if advances {
            self.applied.insert(session_id.to_string(), announcement);
        } else {
            log::debug!(
                "dropping the {announcement:?} of session {session_id}: a later announcement is applied"
            );
        }
        advances
    }

    /// The session directory under the sessions base of the OS user an announcement names — the
    /// daemon's own when it names none.
    fn session_dir_of(&self, os_user: Option<&str>, session_id: &str) -> Option<PathBuf> {
        let os_user = os_user.unwrap_or(&self.daemon_os_user);
        let sessions_base = (self.sessions_base_for)(os_user)?;
        Some(unified_session_dir_path(&sessions_base, session_id))
    }

    fn record_running(&mut self, start: &AgentStart) {
        let Some(session_dir) = self.session_dir_of(start.os_user.as_deref(), &start.session_id)
        else {
            log::warn!(
                "the agent of session {} started for an OS user with no sessions base: its run is not recorded",
                start.session_id
            );
            return;
        };
        let recorded = if self.advances(&start.session_id, (start.seq, Announced::Start)) {
            record_agent_running_on(&*self.fs, &session_dir)
        } else {
            // An end overtook this start, so it found no `running` record to stamp from.
            stamp_agent_stop_time_on(&*self.fs, &session_dir)
        };
        if let Err(error) = recorded {
            log::warn!(
                "the run of session {} could not be recorded in {}: {error}",
                start.session_id,
                session_dir.display()
            );
        }
    }

    fn record_end(&mut self, end: &AgentEnd) {
        // The daemon's own shutdown is not the run's end: the next daemon reactivates the session.
        if end.cause == AgentEndCause::Shutdown {
            return;
        }
        let Some(session_dir) = self.session_dir_of(end.os_user.as_deref(), &end.session_id) else {
            log::warn!(
                "the agent of session {} ended for an OS user with no sessions base: its end is not recorded",
                end.session_id
            );
            return;
        };
        if !self.advances(&end.session_id, (end.seq, Announced::End)) {
            return;
        }
        if let Err(error) = record_agent_ended_on(&*self.fs, &session_dir, &end.outcome) {
            log::warn!(
                "the end of session {} could not be recorded in {}: {error}",
                end.session_id,
                session_dir.display()
            );
        }
    }
}

fn log_missed_starts(missed: u64) {
    log::warn!("the run-record forwarder missed {missed} agent starts while lagging");
}

fn log_missed_ends(missed: u64) {
    log::warn!("the run-record forwarder missed {missed} agent ends while lagging");
}
