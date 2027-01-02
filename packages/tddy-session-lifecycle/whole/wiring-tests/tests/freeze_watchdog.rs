//! The freeze watchdog captures a session that has gone all quiet mid-turn, once per quiet episode,
//! and tells the operator — and never signals its agent (`#hard-stop` 4/5).
//!
//! The agent is a real process that writes nothing and uses no CPU; its session reports
//! `ExecutingTool`. The watchdog is built with a one-second quiet period and ticked by the test at
//! instants it chooses, so no test waits on a clock.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-freeze-watchdog.md

use std::sync::Arc;
use std::time::{Duration, Instant};

use tddy_agent_launch::terminate_capture::FREEZE_CAPTURES_DIR;
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_core::testing::{a_session_metadata, write_session_yaml};
use tddy_daemon_kernel::session_notification::{
    SessionNotificationKind, SessionNotificationSource,
};
use tddy_metrics::OsProcesses;
use tddy_process_capture::OsCapturer;
use tddy_session_activity::freeze_watchdog::FreezeWatchdog;
use tddy_session_activity::session_notifications::{
    RecordingSessionNotificationSubscriber, SessionNotificationBus,
};
use tddy_session_lifecycle::connection_service::svc_freeze_watchdog::CAPTURE_TASK_KIND;
use tddy_session_lifecycle::test_util::{
    test_config, test_host_with_config, HeldMain, StandInTemperament, TestDaemon,
};
use tddy_task_api::api::TaskHandle;

const SESSION: &str = "hard-stop-quiet-session";

/// A daemon publishing to a recorder, holding `SESSION` — whose last report is `status` — with a
/// silent agent.
struct World {
    _temp: tempfile::TempDir,
    daemon: TestDaemon,
    recorder: Arc<RecordingSessionNotificationSubscriber>,
    agent: HeldMain,
    session_dir: std::path::PathBuf,
}

async fn a_session_reporting(status: &str) -> World {
    let temp = tempfile::tempdir().unwrap();
    let sessions_base = temp.path().to_path_buf();
    let session_dir = unified_session_dir_path(&sessions_base, SESSION);
    std::fs::create_dir_all(&session_dir).unwrap();
    write_session_yaml(
        &tddy_fs_testing::DiskFs,
        &session_dir,
        &a_session_metadata()
            .with_session_id(SESSION)
            .with_activity_status(status)
            .without_pid()
            .build(),
    );
    let recorder = Arc::new(RecordingSessionNotificationSubscriber::new());
    let bus = SessionNotificationBus::new().with_subscriber(Arc::clone(&recorder));
    let host = Arc::new(
        test_host_with_config(
            tddy_fs_testing::disk_fs(),
            sessions_base,
            test_config(tddy_fs_testing::disk_fs()),
            tddy_session_lifecycle_testing::a_host_assembly(),
        )
        .with_session_notification_bus(Arc::new(bus))
        .with_agent_capturer(Arc::new(OsCapturer {
            processes: Arc::new(OsProcesses),
        })),
    );
    host.install_sandbox_rpc_bridge();
    let daemon = TestDaemon::from_arc(host);
    let agent = daemon
        .holds_a_main_agent_that(SESSION, StandInTemperament::SitsSilent)
        .await;
    World {
        _temp: temp,
        daemon,
        recorder,
        agent,
        session_dir,
    }
}

impl World {
    /// Tick `watchdog` at each of `ticks` after `t0`, answering every capture task started.
    async fn ticks(
        &self,
        watchdog: &mut FreezeWatchdog,
        t0: Instant,
        ticks: &[Duration],
    ) -> Vec<Arc<TaskHandle>> {
        let mut started = Vec::new();
        for after in ticks {
            started.extend(
                self.daemon
                    .connection()
                    .tick_freeze_watchdog(watchdog, &OsProcesses, t0 + *after)
                    .await,
            );
        }
        started
    }

    /// The capture directories written for `SESSION`.
    fn captures(&self) -> Vec<std::path::PathBuf> {
        match std::fs::read_dir(self.session_dir.join(FREEZE_CAPTURES_DIR)) {
            Ok(entries) => entries.map(|e| e.unwrap().path()).collect(),
            Err(_) => Vec::new(),
        }
    }
}

/// Wait for `task` to reach a terminal status.
async fn ends(task: &TaskHandle) {
    let mut status = task.status_watch();
    tokio::time::timeout(Duration::from_secs(30), async {
        while !status.borrow().is_terminal() {
            status.changed().await.expect("the task reports its end");
        }
    })
    .await
    .expect("the capture task ends within its budget");
}

fn seconds(n: u64) -> Duration {
    Duration::from_secs(n)
}

#[tokio::test]
async fn a_session_quiet_mid_turn_for_the_configured_time_is_captured_and_the_operator_told() {
    // Given a session mid-turn whose agent is silent, and a watchdog flagging one quiet second
    let world = a_session_reporting("ExecutingTool").await;
    let mut watchdog = FreezeWatchdog::new(seconds(1));

    // When it is ticked now and two seconds later
    let started = world
        .ticks(&mut watchdog, Instant::now(), &[seconds(0), seconds(2)])
        .await;

    // Then one kept capture_agent task captured it, into a quiet-too-long capture directory, and
    // the operator was told where
    assert_eq!(started.len(), 1, "one capture");
    let task = &started[0];
    assert_eq!(task.kind, CAPTURE_TASK_KIND);
    assert_eq!(task.session_id, SESSION);
    assert_eq!(task.retention(), tddy_task_api::api::Retention::Kept);
    ends(task).await;
    let captures = world.captures();
    assert_eq!(captures.len(), 1, "{captures:?}");
    assert!(
        captures[0].to_string_lossy().ends_with("-quiet-too-long"),
        "{captures:?}"
    );
    let told: Vec<_> = world
        .recorder
        .received()
        .into_iter()
        .filter(|n| n.source == SessionNotificationSource::AgentCaptured)
        .collect();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].kind, SessionNotificationKind::AttentionRequired);
    let notice = told[0].captured.as_ref().expect("the capture");
    assert_eq!(notice.trigger, "quiet-too-long");
    assert_eq!(notice.pid, world.agent.pid);
    assert_eq!(notice.path, captures[0]);
}

#[tokio::test]
async fn a_frozen_session_is_captured_once_per_quiet_episode() {
    // Given a session mid-turn whose agent is silent
    let world = a_session_reporting("ExecutingTool").await;
    let mut watchdog = FreezeWatchdog::new(seconds(1));

    // When it is ticked four times while it stays silent
    let started = world
        .ticks(
            &mut watchdog,
            Instant::now(),
            &[seconds(0), seconds(2), seconds(4), seconds(6)],
        )
        .await;

    // Then it was captured once
    assert_eq!(started.len(), 1);
    ends(&started[0]).await;
    assert_eq!(world.captures().len(), 1);
}

#[tokio::test]
async fn a_session_waiting_for_the_operator_is_never_flagged() {
    // Given a session waiting for the operator's input, whose agent is silent
    let world = a_session_reporting("WaitingForInput").await;
    let mut watchdog = FreezeWatchdog::new(seconds(1));

    // When it is ticked for a while
    let started = world
        .ticks(
            &mut watchdog,
            Instant::now(),
            &[seconds(0), seconds(2), seconds(60)],
        )
        .await;

    // Then nothing was captured
    assert!(started.is_empty());
    assert!(world.captures().is_empty());
}

#[tokio::test]
async fn the_watchdog_never_signals_the_agent() {
    // Given a session mid-turn whose silent agent dies of any signal
    let world = a_session_reporting("ExecutingTool").await;
    let mut watchdog = FreezeWatchdog::new(seconds(1));

    // When the watchdog flags and captures it
    let started = world
        .ticks(&mut watchdog, Instant::now(), &[seconds(0), seconds(2)])
        .await;
    assert_eq!(started.len(), 1);
    ends(&started[0]).await;

    // Then the agent still runs
    assert!(world.agent.is_running(), "the watchdog ended the agent");
}
