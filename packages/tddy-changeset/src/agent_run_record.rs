//! The end of a session's agent run, which also stamps the session's record. The record itself —
//! the file, its values, its reader and the `running` write — is the format library's
//! [`tddy_changeset_format::agent_run_record`].

use std::path::Path;

pub use tddy_changeset_format::agent_run_record::{
    agent_run_on, record_agent_running_on, AgentRun, AGENT_RUN_RECORD,
};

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
    let ended = AgentRun::Ended {
        at,
        outcome: outcome.to_string(),
    };
    fs.write(
        &session_dir.join(AGENT_RUN_RECORD),
        ended.to_record().as_bytes(),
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
