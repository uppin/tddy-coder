//! Acceptance: a session's agent run is recorded in its directory from the session manager's own
//! announcements, and a daemon shutdown is not an end (`#live-truth` 1/5).
//!
//! The manager is real and runs a real stub agent in a PTY; the forwarder writes to a temporary
//! sessions base, read back through the record module.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-07-agent-run-record.md

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tddy_cli_sessions::cli_session_manager::CliSessionManager;
use tddy_core::agent_run_record::{agent_run_on, AgentRun};
use tddy_core::session_metadata::{
    read_session_metadata_on, write_initial_tool_session_metadata_on, write_session_metadata_on,
    InitialToolSessionMetadataOpts,
};
use tddy_session_lifecycle::agent_run_records::record_agent_runs;
use tddy_testing_commons::wait::eventually;

const SESSION: &str = "01a24ef9-8dd9-7371-965d-581d9df9eecb";
const AN_OLD_TIME: &str = "2026-01-01T00:00:00+00:00";
/// A safety net for the stub to start or exit and the record to follow, not a prediction.
const OBSERVE: Duration = Duration::from_secs(10);
/// How long a record is watched for *not* changing after the shutdown's ends were announced. The
/// forwarder writes an end within milliseconds of its announcement; a write that did happen would
/// land well inside this.
const HELD: Duration = Duration::from_millis(300);

/// A sessions base holding `SESSION`'s directory, and a manager whose announcements the
/// forwarder writes there.
struct ARecordingDaemon {
    _base: tempfile::TempDir,
    session_dir: PathBuf,
    work_dir: tempfile::TempDir,
    manager: CliSessionManager,
}

fn a_recording_daemon() -> ARecordingDaemon {
    let base = tempfile::tempdir().unwrap();
    let session_dir = base.path().join("sessions").join(SESSION);
    std::fs::create_dir_all(&session_dir).unwrap();
    write_initial_tool_session_metadata_on(
        &tddy_fs_testing::DiskFs,
        &session_dir,
        InitialToolSessionMetadataOpts {
            project_id: "a-project".to_string(),
            ..InitialToolSessionMetadataOpts::default()
        },
    )
    .unwrap();
    let mut metadata = read_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir).unwrap();
    metadata.updated_at = AN_OLD_TIME.to_string();
    write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &metadata).unwrap();
    let manager = CliSessionManager::new(tddy_fs_testing::disk_fs());
    let base_path = base.path().to_path_buf();
    record_agent_runs(
        manager.agent_starts(),
        manager.agent_ends(),
        tddy_fs_testing::disk_fs(),
        Arc::new(move |_os_user: &str| Some(base_path.clone())),
        "the-daemon-user".to_string(),
    );
    ARecordingDaemon {
        _base: base,
        session_dir,
        work_dir: tempfile::tempdir().unwrap(),
        manager,
    }
}

impl ARecordingDaemon {
    /// Run a stub agent with `body` as `SESSION`'s main.
    async fn runs_an_agent(&self, body: &str) {
        let path = self.work_dir.path().join("stub_agent.sh");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        self.manager
            .spawn_rendered_main(
                SESSION,
                "agent-cli",
                self.work_dir.path().to_path_buf(),
                "",
                vec![path.to_string_lossy().into_owned()],
                Vec::new(),
                None,
                None,
            )
            .await
            .expect("the stub agent spawned");
    }

    fn run(&self) -> Option<AgentRun> {
        agent_run_on(&tddy_fs_testing::DiskFs, &self.session_dir)
    }

    fn updated_at(&self) -> String {
        read_session_metadata_on(&tddy_fs_testing::DiskFs, &self.session_dir)
            .unwrap()
            .updated_at
    }

    async fn the_record_reads(&self, what: &str, wanted: impl Fn(&Option<AgentRun>) -> bool) {
        eventually(what, OBSERVE, || {
            let run = self.run();
            wanted(&run)
                .then_some(())
                .ok_or_else(|| format!("the record reads {run:?}"))
        })
        .await;
    }
}

fn is_running(run: &Option<AgentRun>) -> bool {
    matches!(run, Some(AgentRun::Running { .. }))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_started_session_records_its_agent_running() {
    // Given a daemon recording agent runs
    let daemon = a_recording_daemon();

    // When a session's main agent starts
    daemon.runs_an_agent("exec sleep 300").await;

    // Then the session's directory records its agent running
    daemon
        .the_record_reads("the run to be recorded running", is_running)
        .await;
    daemon.manager.stop_session(SESSION).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_exited_agent_records_ended_with_its_outcome_and_stamps_updated_at() {
    // Given a daemon recording agent runs
    let daemon = a_recording_daemon();

    // When a session's main agent runs and exits with code 3
    daemon.runs_an_agent("exit 3").await;

    // Then the record reads ended with that outcome, and the record's stop time is stamped
    daemon
        .the_record_reads(
            "the run to be recorded ended with exit code 3",
            |run| matches!(run, Some(AgentRun::Ended { outcome, .. }) if outcome == "exit code 3"),
        )
        .await;
    assert_ne!(
        daemon.updated_at(),
        AN_OLD_TIME,
        "the end stamps {}'s .session.yaml",
        daemon.session_dir.display()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_daemon_shutdown_leaves_a_running_session_recorded_running() {
    // Given a session whose agent runs, recorded running
    let daemon = a_recording_daemon();
    daemon.runs_an_agent("exec sleep 300").await;
    daemon
        .the_record_reads("the run to be recorded running", is_running)
        .await;

    let mut ends = daemon.manager.agent_ends();

    // When the daemon shuts down, cancelling every agent
    daemon.manager.kill_all().await;
    tokio::time::timeout(OBSERVE, ends.recv())
        .await
        .expect("the shutdown announced the agent's end")
        .expect("the announcement channel is open");

    // Then the session still reads running, for the next daemon to reactivate
    tokio::time::sleep(HELD).await;
    assert!(
        is_running(&daemon.run()),
        "a shutdown is not an end: the record reads {:?}",
        daemon.run()
    );
}
