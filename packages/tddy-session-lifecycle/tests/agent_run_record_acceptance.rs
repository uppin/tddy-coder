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

use tddy_cli_sessions::cli_session_manager::{
    AgentEnd, AgentEndCause, AgentStart, CliSessionManager,
};
use tddy_core::agent_run_record::{agent_run_on, AgentRun};
use tddy_core::session_metadata::{
    read_session_metadata_on, write_initial_tool_session_metadata_on, write_session_metadata_on,
    InitialToolSessionMetadataOpts,
};
use tddy_session_lifecycle::agent_run_records::record_agent_runs;
use tddy_testing_commons::wait::eventually;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;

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
    forwarder: JoinHandle<()>,
}

/// A temporary sessions base holding `SESSION`'s directory, last updated at [`AN_OLD_TIME`].
fn a_sessions_base() -> (tempfile::TempDir, PathBuf) {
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
    (base, session_dir)
}

fn a_recording_daemon() -> ARecordingDaemon {
    let (base, session_dir) = a_sessions_base();
    let manager = CliSessionManager::new(tddy_fs_testing::disk_fs());
    let base_path = base.path().to_path_buf();
    let forwarder = record_agent_runs(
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
        forwarder,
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

    /// Stop the manager announcing, let the recorder write everything announced so far, and read
    /// what it left: the run and the session's `updated_at`. An end can overtake its run's start
    /// (they travel on two channels), so the record and its stamp are not written in one step;
    /// the recorder's stop is the event after which both are final.
    async fn finishes(self) -> (Option<AgentRun>, String) {
        drop(self.manager);
        tokio::time::timeout(OBSERVE, self.forwarder)
            .await
            .expect("the recorder stopped once the manager's announcements closed")
            .expect("the recorder stopped cleanly");
        let updated_at = read_session_metadata_on(&tddy_fs_testing::DiskFs, &self.session_dir)
            .unwrap()
            .updated_at;
        let run = agent_run_on(&tddy_fs_testing::DiskFs, &self.session_dir);
        (run, updated_at)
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
    let mut ends = daemon.manager.agent_ends();

    // When a session's main agent runs and exits with code 3, and its end is announced
    daemon.runs_an_agent("exit 3").await;
    tokio::time::timeout(OBSERVE, ends.recv())
        .await
        .expect("the agent's end was announced")
        .expect("the announcement channel is open");
    let session_dir = daemon.session_dir.clone();
    let (run, updated_at) = daemon.finishes().await;

    // Then the record reads ended with that outcome, and the record's stop time is stamped
    assert!(
        matches!(&run, Some(AgentRun::Ended { outcome, .. }) if outcome == "exit code 3"),
        "the record reads {run:?}"
    );
    assert_ne!(
        updated_at,
        AN_OLD_TIME,
        "the end stamps {}'s .session.yaml",
        session_dir.display()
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

/// The recorder fed by hand, numbering its announcements from a manager's sequence.
struct ARecorder {
    _base: tempfile::TempDir,
    session_dir: PathBuf,
    manager: CliSessionManager,
    starts: broadcast::Sender<AgentStart>,
    ends: broadcast::Sender<AgentEnd>,
    forwarder: JoinHandle<()>,
}

fn a_recorder() -> ARecorder {
    let (base, session_dir) = a_sessions_base();
    let (starts, start_announcements) = broadcast::channel(4);
    let (ends, end_announcements) = broadcast::channel(4);
    let base_path = base.path().to_path_buf();
    let forwarder = record_agent_runs(
        start_announcements,
        end_announcements,
        tddy_fs_testing::disk_fs(),
        Arc::new(move |_os_user: &str| Some(base_path.clone())),
        "the-daemon-user".to_string(),
    );
    ARecorder {
        _base: base,
        session_dir,
        manager: CliSessionManager::new(tddy_fs_testing::disk_fs()),
        starts,
        ends,
        forwarder,
    }
}

impl ARecorder {
    fn next_seq(&self) -> u64 {
        self.manager.next_agent_seq()
    }

    fn announces_a_start(&self, seq: u64) {
        self.starts
            .send(AgentStart {
                session_id: SESSION.to_string(),
                os_user: None,
                seq,
            })
            .unwrap();
    }

    fn announces_an_end(&self, seq: u64) {
        self.ends
            .send(AgentEnd {
                session_id: SESSION.to_string(),
                os_user: None,
                outcome: "exit code 3".to_string(),
                exit_code: Some(3),
                cause: AgentEndCause::Exited,
                seq,
            })
            .unwrap();
    }

    async fn the_record_reads(&self, what: &str, wanted: impl Fn(&Option<AgentRun>) -> bool) {
        eventually(what, OBSERVE, || {
            let run = agent_run_on(&tddy_fs_testing::DiskFs, &self.session_dir);
            wanted(&run)
                .then_some(())
                .ok_or_else(|| format!("the record reads {run:?}"))
        })
        .await;
    }

    /// Stop announcing, let the recorder write what is queued, and read what it left.
    async fn finishes(self) -> (Option<AgentRun>, String) {
        drop((self.starts, self.ends));
        self.forwarder.await.expect("the recorder stopped cleanly");
        let updated_at = read_session_metadata_on(&tddy_fs_testing::DiskFs, &self.session_dir)
            .unwrap()
            .updated_at;
        let run = agent_run_on(&tddy_fs_testing::DiskFs, &self.session_dir);
        (run, updated_at)
    }
}

fn is_ended(run: &Option<AgentRun>) -> bool {
    matches!(run, Some(AgentRun::Ended { .. }))
}

#[tokio::test]
async fn an_end_delivered_before_its_runs_start_stays_ended() {
    // Given a run whose start was numbered before its process existed
    let recorder = a_recorder();
    let start = recorder.next_seq();
    // and whose end is observed and delivered before that start is announced
    let end = recorder.next_seq();
    recorder.announces_an_end(end);
    recorder
        .the_record_reads("the end to be recorded", is_ended)
        .await;

    // When the start is announced
    recorder.announces_a_start(start);
    let (run, updated_at) = recorder.finishes().await;

    // Then the run still reads ended, its stop time stamped
    assert!(is_ended(&run), "the record reads {run:?}");
    assert_ne!(updated_at, AN_OLD_TIME);
}

#[tokio::test]
async fn a_start_after_an_end_records_the_session_running_again() {
    // Given a recorded end
    let recorder = a_recorder();
    recorder.announces_an_end(recorder.next_seq());
    recorder
        .the_record_reads("the end to be recorded", is_ended)
        .await;

    // When the session is resumed
    recorder.announces_a_start(recorder.next_seq());
    let (run, _) = recorder.finishes().await;

    // Then it reads running
    assert!(is_running(&run), "the record reads {run:?}");
}

#[tokio::test]
async fn an_end_numbered_like_an_applied_start_wins() {
    // Given a recorded start
    let recorder = a_recorder();
    let seq = recorder.next_seq();
    recorder.announces_a_start(seq);
    recorder
        .the_record_reads("the start to be recorded", is_running)
        .await;

    // When an end with the same number arrives
    recorder.announces_an_end(seq);
    let (run, _) = recorder.finishes().await;

    // Then the run reads ended
    assert!(is_ended(&run), "the record reads {run:?}");
}

#[tokio::test]
async fn a_start_numbered_like_an_applied_end_is_dropped() {
    // Given a recorded end
    let recorder = a_recorder();
    let seq = recorder.next_seq();
    recorder.announces_an_end(seq);
    recorder
        .the_record_reads("the end to be recorded", is_ended)
        .await;

    // When a start with the same number arrives
    recorder.announces_a_start(seq);
    let (run, _) = recorder.finishes().await;

    // Then the run still reads ended
    assert!(is_ended(&run), "the record reads {run:?}");
}
