//! The durable record of a session's agent run: the file `agent-run` in the session directory,
//! holding `running <rfc3339>` while the session's main agent runs and `ended <rfc3339> <outcome>`
//! once its end is confirmed (docs/ft/daemon/1-WIP/PRD-2026-12-07-agent-run-record.md).
//!
//! A file beside `.session.yaml` rather than a field of it, for the reason `worktree-removed` is:
//! `SessionMetadata` refuses unknown fields, so a daemon that predates the field could no longer
//! read the record. A session with no file was written by a daemon that predates the record; its
//! readers treat it as they did before the record existed.
//!
//! The daemon writes it from the agent's own lifecycle: `running` when a main agent terminal
//! registers (start, resume, re-attach), `ended` when its end is confirmed — never for an end the
//! daemon's own shutdown caused, so a session running when the daemon stopped still reads
//! `running` afterwards. Recording an end also stamps `.session.yaml`, so it lives in
//! `tddy-changeset`.

use std::path::Path;

/// The record's file name in the session directory.
pub const AGENT_RUN_RECORD: &str = "agent-run";

/// What a session's directory records of its agent's run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentRun {
    /// The main agent started (or resumed, or was re-attached) at `since` and no end is recorded.
    Running { since: String },
    /// The main agent's end was confirmed at `at`, with the outcome its announcement named.
    Ended { at: String, outcome: String },
}

impl AgentRun {
    /// The text the record file holds for this run.
    #[must_use]
    pub fn to_record(&self) -> String {
        match self {
            Self::Running { since } => format!("running {since}\n"),
            Self::Ended { at, outcome } => format!("ended {at} {outcome}\n"),
        }
    }
}

/// Record in `session_dir` that its session's main agent runs, from now.
pub fn record_agent_running_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
) -> std::io::Result<()> {
    let run = AgentRun::Running {
        since: chrono::Utc::now().to_rfc3339(),
    };
    fs.write(
        &session_dir.join(AGENT_RUN_RECORD),
        run.to_record().as_bytes(),
    )
}

/// What `session_dir` records of its agent's run; `None` when it holds no record (a session
/// written by a daemon that predates it) or the record cannot be read.
#[must_use]
pub fn agent_run_on(fs: &dyn tddy_fs_contract::Fs, session_dir: &Path) -> Option<AgentRun> {
    let contents = fs
        .read_to_string(&session_dir.join(AGENT_RUN_RECORD))
        .ok()?;
    let mut words = contents.split_whitespace();
    match words.next()? {
        "running" => Some(AgentRun::Running {
            since: words.next()?.to_string(),
        }),
        "ended" => Some(AgentRun::Ended {
            at: words.next()?.to_string(),
            outcome: words.collect::<Vec<_>>().join(" "),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use tddy_fs_testing::MemFs;

    fn a_session_dir() -> PathBuf {
        PathBuf::from("/sessions/01a24ef9-8dd9-7371-965d-581d9df9eecb")
    }

    #[test]
    fn a_session_with_no_record_reads_none() {
        // Given
        let fs = MemFs::new();

        // When
        let run = agent_run_on(&fs, &a_session_dir());

        // Then
        assert_eq!(run, None);
    }

    #[test]
    fn a_running_agent_reads_back_running() {
        // Given
        let fs = MemFs::new();
        let dir = a_session_dir();
        tddy_fs_contract::Fs::create_dir_all(&fs, &dir).unwrap();

        // When
        record_agent_running_on(&fs, &dir).unwrap();

        // Then
        assert!(
            matches!(agent_run_on(&fs, &dir), Some(AgentRun::Running { .. })),
            "a recorded run reads back running, got {:?}",
            agent_run_on(&fs, &dir)
        );
    }
}
