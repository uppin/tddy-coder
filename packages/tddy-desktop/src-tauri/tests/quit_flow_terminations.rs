//! Quitting Tddy Desktop waits for its agents' termination tasks, reporting each change of what
//! remains, and Force quit kills them at once (`#hard-stop` 5/5).
//!
//! [`drive_quit`] runs against a real in-process daemon host holding real stub agents, as the
//! desktop's own process does. The Tauri glue that connects it to the run loop and the page is
//! not exercised here.
//!
//! PRD: docs/ft/desktop/1-WIP/PRD-2026-12-09-hard-stop-quit-dialog.md

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_core::testing::{a_session_metadata, write_session_yaml};
use tddy_desktop::quit_flow::{drive_quit, QuitEnding, ShutdownProgress};
use tddy_session_lifecycle::test_util::{
    test_config, test_service_with_config, StandInTemperament, TestDaemon,
};
use tokio::sync::Notify;

/// A daemon whose grace is `grace_secs`, holding the recorded sessions `session_ids`.
fn a_daemon_with_a_grace_of(
    grace_secs: u64,
    session_ids: &[&str],
) -> (tempfile::TempDir, TestDaemon) {
    let temp = tempfile::tempdir().unwrap();
    for session_id in session_ids {
        let session_dir = unified_session_dir_path(temp.path(), session_id);
        std::fs::create_dir_all(&session_dir).unwrap();
        write_session_yaml(
            &tddy_fs::DiskFs,
            &session_dir,
            &a_session_metadata()
                .with_session_id(*session_id)
                .without_pid()
                .build(),
        );
    }
    let fs: Arc<dyn tddy_fs::Fs> = Arc::new(tddy_fs::DiskFs);
    let mut config = test_config(fs.clone());
    config.session_stop.grace_secs = grace_secs;
    let daemon = test_service_with_config(
        fs,
        temp.path().to_path_buf(),
        config,
        tddy_session_lifecycle_testing::a_host_assembly(),
    );
    (temp, daemon)
}

/// Every progress report a quit made, in order.
#[derive(Default, Clone)]
struct Reports(Arc<Mutex<Vec<ShutdownProgress>>>);

impl Reports {
    fn record(&self) -> impl Fn(ShutdownProgress) + Send + Sync + 'static {
        let reports = Arc::clone(&self.0);
        move |progress| reports.lock().unwrap().push(progress)
    }

    fn all(&self) -> Vec<ShutdownProgress> {
        self.0.lock().unwrap().clone()
    }
}

#[tokio::test]
async fn a_quit_with_running_agents_waits_for_their_termination_tasks_then_exits() {
    // Given two running agents that exit on SIGTERM
    let (_temp, daemon) = a_daemon_with_a_grace_of(10, &["first", "second"]);
    let first = daemon.holds_a_main_agent("first").await;
    let second = daemon.holds_a_main_agent("second").await;
    let reports = Reports::default();

    // When the app quits
    let ending = drive_quit(daemon.connection(), &Notify::new(), &reports.record()).await;

    // Then it waited for both terminations, reporting both first and none left at the end
    assert_eq!(ending, QuitEnding::AllEnded);
    assert!(!first.is_running() && !second.is_running());
    let all = reports.all();
    let opening = all.first().expect("a first progress report");
    assert_eq!(opening.total, 2);
    let mut opening_sessions: Vec<&str> = opening
        .remaining
        .iter()
        .map(|row| row.session_id.as_str())
        .collect();
    opening_sessions.sort_unstable();
    assert_eq!(opening_sessions, ["first", "second"]);
    assert!(all.last().unwrap().remaining.is_empty());
}

#[tokio::test]
async fn force_quit_kills_every_remaining_agent_at_once_and_exits() {
    // Given an agent that ignores SIGTERM, on a daemon whose grace is a minute, being quit
    let (_temp, daemon) = a_daemon_with_a_grace_of(60, &["frozen"]);
    let agent = daemon
        .holds_a_main_agent_that("frozen", StandInTemperament::IgnoresSigterm)
        .await;
    let force = Arc::new(Notify::new());
    let (reported, mut first_report) = tokio::sync::mpsc::unbounded_channel();
    let quitting = {
        let daemon = daemon.clone();
        let force = Arc::clone(&force);
        tokio::spawn(async move {
            let on_progress = move |progress: ShutdownProgress| {
                let _ = reported.send(progress);
            };
            drive_quit(daemon.connection(), &force, &on_progress).await
        })
    };
    let opening = tokio::time::timeout(Duration::from_secs(10), first_report.recv())
        .await
        .expect("the quit reports its terminations")
        .expect("a progress report");
    assert_eq!(opening.remaining.len(), 1);

    // When Force quit is pressed
    force.notify_one();

    // Then the quit ends at once, forced, with the agent killed — long before its grace
    let ending = tokio::time::timeout(Duration::from_secs(5), quitting)
        .await
        .expect("a forced quit ends at once")
        .expect("the quit task");
    assert_eq!(ending, QuitEnding::Forced);
    assert!(!agent.is_running(), "the agent outlived Force quit");
}

#[tokio::test]
async fn a_quit_with_no_running_agent_exits_at_once() {
    // Given a daemon holding no agent
    let (_temp, daemon) = a_daemon_with_a_grace_of(30, &[]);
    let reports = Reports::default();

    // When the app quits
    let ending = tokio::time::timeout(
        Duration::from_secs(5),
        drive_quit(daemon.connection(), &Notify::new(), &reports.record()),
    )
    .await
    .expect("a quit with nothing to wait for is immediate");

    // Then it ended with nothing to report but an empty quit, which shows no dialog
    assert_eq!(ending, QuitEnding::AllEnded);
    assert!(
        reports.all().iter().all(|p| p.total == 0),
        "{:?}",
        reports.all()
    );
}
