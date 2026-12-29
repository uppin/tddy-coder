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
//! `running` afterwards.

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

/// Record in `session_dir` that its session's main agent runs, from now.
pub fn record_agent_running_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
) -> std::io::Result<()> {
    fs.write(
        &session_dir.join(AGENT_RUN_RECORD),
        format!("running {}\n", chrono::Utc::now().to_rfc3339()).as_bytes(),
    )
}

/// Record in `session_dir` that its session's main agent ended, now, with `outcome`. When the
/// record said `running`, also stamp `.session.yaml` `updated_at` with the end time, so the
/// drawer's "most recently stopped" order holds (docs/dev/todo/2026-11-24-session-stop-time-not-recorded.md).
pub fn record_agent_ended_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    outcome: &str,
) -> std::io::Result<()> {
    let at = chrono::Utc::now().to_rfc3339();
    if matches!(
        agent_run_on(fs, session_dir),
        Some(AgentRun::Running { .. })
    ) {
        stamp_updated_at(fs, session_dir, &at)?;
    }
    fs.write(
        &session_dir.join(AGENT_RUN_RECORD),
        format!("ended {at} {outcome}\n").as_bytes(),
    )
}

/// Stamp `.session.yaml` `updated_at` with the end time `session_dir` records, if it records an
/// end: for a run whose end was written before its start was, which therefore found no `running`
/// record to stamp from.
pub fn stamp_agent_stop_time_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
) -> std::io::Result<()> {
    match agent_run_on(fs, session_dir) {
        Some(AgentRun::Ended { at, .. }) => stamp_updated_at(fs, session_dir, &at),
        Some(AgentRun::Running { .. }) | None => Ok(()),
    }
}

fn stamp_updated_at(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    at: &str,
) -> std::io::Result<()> {
    let mut metadata = crate::session_metadata::read_session_metadata_on(fs, session_dir)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    metadata.updated_at = at.to_string();
    crate::session_metadata::write_session_metadata_on(fs, session_dir, &metadata)
        .map_err(|error| std::io::Error::other(error.to_string()))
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
    use crate::session_metadata::{
        read_session_metadata_on, write_initial_tool_session_metadata_on,
        write_session_metadata_on, InitialToolSessionMetadataOpts,
    };
    use std::path::PathBuf;
    use tddy_fs_testing::MemFs;

    const AN_OLD_TIME: &str = "2026-01-01T00:00:00+00:00";

    fn a_session_dir(fs: &MemFs) -> PathBuf {
        let dir = PathBuf::from("/sessions/01a24ef9-8dd9-7371-965d-581d9df9eecb");
        write_initial_tool_session_metadata_on(
            fs,
            &dir,
            InitialToolSessionMetadataOpts {
                project_id: "a-project".to_string(),
                ..InitialToolSessionMetadataOpts::default()
            },
        )
        .unwrap();
        let mut metadata = read_session_metadata_on(fs, &dir).unwrap();
        metadata.updated_at = AN_OLD_TIME.to_string();
        write_session_metadata_on(fs, &dir, &metadata).unwrap();
        dir
    }

    fn updated_at(fs: &MemFs, dir: &Path) -> String {
        read_session_metadata_on(fs, dir).unwrap().updated_at
    }

    #[test]
    fn a_session_with_no_record_reads_none() {
        // Given
        let fs = MemFs::new();
        let dir = a_session_dir(&fs);

        // When
        let run = agent_run_on(&fs, &dir);

        // Then
        assert_eq!(run, None);
    }

    #[test]
    fn a_running_agent_reads_back_running() {
        // Given
        let fs = MemFs::new();
        let dir = a_session_dir(&fs);

        // When
        record_agent_running_on(&fs, &dir).unwrap();

        // Then
        assert!(
            matches!(agent_run_on(&fs, &dir), Some(AgentRun::Running { .. })),
            "a recorded run reads back running, got {:?}",
            agent_run_on(&fs, &dir)
        );
    }

    #[test]
    fn an_ended_agent_reads_back_ended_with_its_outcome() {
        // Given
        let fs = MemFs::new();
        let dir = a_session_dir(&fs);
        record_agent_running_on(&fs, &dir).unwrap();

        // When
        record_agent_ended_on(&fs, &dir, "exit code 0").unwrap();

        // Then
        assert!(
            matches!(
                agent_run_on(&fs, &dir),
                Some(AgentRun::Ended { ref outcome, .. }) if outcome == "exit code 0"
            ),
            "an ended run reads back ended with its outcome, got {:?}",
            agent_run_on(&fs, &dir)
        );
    }

    #[test]
    fn an_end_after_a_running_record_stamps_updated_at() {
        // Given
        let fs = MemFs::new();
        let dir = a_session_dir(&fs);
        record_agent_running_on(&fs, &dir).unwrap();

        // When
        record_agent_ended_on(&fs, &dir, "exit code 1").unwrap();

        // Then
        assert_ne!(updated_at(&fs, &dir), AN_OLD_TIME);
    }

    #[test]
    fn an_end_without_a_running_record_leaves_updated_at_alone() {
        // Given
        let fs = MemFs::new();
        let dir = a_session_dir(&fs);

        // When
        record_agent_ended_on(&fs, &dir, "exit code 1").unwrap();

        // Then
        assert_eq!(updated_at(&fs, &dir), AN_OLD_TIME);
    }

    #[test]
    fn a_resume_after_an_end_reads_back_running_again() {
        // Given
        let fs = MemFs::new();
        let dir = a_session_dir(&fs);
        record_agent_running_on(&fs, &dir).unwrap();
        record_agent_ended_on(&fs, &dir, "stopped").unwrap();

        // When
        record_agent_running_on(&fs, &dir).unwrap();

        // Then
        assert!(matches!(
            agent_run_on(&fs, &dir),
            Some(AgentRun::Running { .. })
        ));
    }
}
