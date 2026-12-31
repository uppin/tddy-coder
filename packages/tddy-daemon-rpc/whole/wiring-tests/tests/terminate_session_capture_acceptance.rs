//! Acceptance: an agent that outlives its stop grace is captured before it is killed, and the
//! `TerminateSession` tool names the capture (`#hard-stop` 2/5), over the OS's real capturer.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-freeze-capture.md

#[path = "../../../tests/support/mod.rs"]
mod support;

use std::path::PathBuf;
use std::sync::Arc;

use support::{a_host_capturing_with, a_workspace_in, Host, InProcessPeers, HOST_A, THIS_PROJECT};
use tddy_agent_launch::terminate_capture::FREEZE_CAPTURES_DIR;
use tddy_metrics::OsProcesses;
use tddy_process_capture::{read_summary, OsCapturer, PS_FILE};
use tddy_rpc::Request;
use tddy_service::proto::exec_tools::{ExecToolService, ExecuteToolRequest};
use tddy_session_lifecycle::test_util::{test_config, StandInTemperament, TEST_TOKEN};
use tddy_task_api::api::TaskHandle;

struct World {
    a: Host,
    home: String,
    on_a: String,
}

/// A host that captures with the OS's own tools and gives a stopped agent `grace_secs` after
/// SIGTERM, holding a project home and one session.
async fn a_world_with_a_grace_of(grace_secs: u64) -> World {
    let peers = Arc::new(InProcessPeers::default());
    let mut config = test_config(tddy_fs_testing::disk_fs());
    config.session_stop.grace_secs = grace_secs;
    let a = a_host_capturing_with(
        HOST_A,
        &peers,
        config,
        Arc::new(OsCapturer {
            processes: Arc::new(OsProcesses),
        }),
    );
    let home = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    a.make_project_home(&home);
    let on_a = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    World { a, home, on_a }
}

/// What the `TerminateSession` tool answered.
struct TerminateAnswer {
    outcome: String,
    /// The capture taken before the kill; empty when none was.
    capture_path: String,
}

impl World {
    /// The home session terminates `session_id` on host-a, and reads the tool's answer.
    async fn terminates(&self, session_id: &str) -> TerminateAnswer {
        let answer = self
            .a
            .daemon
            .execute_tool(Request::direct(ExecuteToolRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: self.home.clone(),
                tool_name: "TerminateSession".to_string(),
                args_json: serde_json::json!({ "session_id": session_id }).to_string(),
                daemon_instance_id: String::new(),
                conversation_id: String::new(),
            }))
            .await
            .unwrap_or_else(|s| panic!("TerminateSession is served to the home session: {s}"))
            .into_inner();
        assert!(!answer.is_error, "{}", answer.error_message);
        let json: serde_json::Value =
            serde_json::from_str(&answer.result_json).expect("the tool answers JSON");
        TerminateAnswer {
            outcome: json["outcome"].as_str().unwrap_or_default().to_string(),
            capture_path: json["capture_path"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
        }
    }

    /// The `terminate_session` task host-a ran for `session_id`, once one exists.
    async fn termination_task_of(&self, session_id: &str) -> Option<Arc<TaskHandle>> {
        self.a
            .daemon
            .connection()
            .task_registry()
            .list()
            .await
            .into_iter()
            .find(|task| task.kind == "terminate_session" && task.session_id == session_id)
    }

    /// Every capture directory taken of `session_id` on host-a.
    fn captures_taken_of(&self, session_id: &str) -> Vec<PathBuf> {
        let captures = tddy_core::session_lifecycle::unified_session_dir_path(
            self.a.sessions.path(),
            session_id,
        )
        .join(FREEZE_CAPTURES_DIR);
        match std::fs::read_dir(captures) {
            Ok(entries) => entries.map(|e| e.unwrap().path()).collect(),
            Err(_) => Vec::new(),
        }
    }
}

#[tokio::test]
async fn an_agent_still_alive_after_its_grace_is_captured_before_it_is_killed() {
    // Given a session whose agent ignores SIGTERM, on a host whose grace is one second
    let world = a_world_with_a_grace_of(1).await;
    let agent = world
        .a
        .daemon
        .holds_a_main_agent_that(&world.on_a, StandInTemperament::IgnoresSigterm)
        .await;

    // When the home session terminates it
    let answer = world.terminates(&world.on_a).await;

    // Then it was killed, after one capture whose summary names it as the root, and whose ps line
    // shows it still running when the capture was taken
    assert_eq!(answer.outcome, "KILLED_AFTER_GRACE");
    assert!(!agent.is_running());
    let captures = world.captures_taken_of(&world.on_a);
    assert_eq!(captures.len(), 1, "{captures:?}");
    let summary = read_summary(&captures[0]).expect("the capture has a summary");
    assert_eq!(summary.root_pid, agent.pid);
    assert!(summary.tree_pids.contains(&agent.pid));
    let ps = std::fs::read_to_string(captures[0].join(PS_FILE)).expect("ps.txt");
    assert!(
        ps.lines()
            .any(|line| line.split_whitespace().next() == Some(&agent.pid.to_string())),
        "the capture does not show the agent running:\n{ps}"
    );
}

#[tokio::test]
async fn the_stop_answers_the_capture_directory_and_the_task_log_names_it() {
    // Given a session whose agent ignores SIGTERM, on a host whose grace is one second
    let world = a_world_with_a_grace_of(1).await;
    let _agent = world
        .a
        .daemon
        .holds_a_main_agent_that(&world.on_a, StandInTemperament::IgnoresSigterm)
        .await;

    // When the home session terminates it
    let answer = world.terminates(&world.on_a).await;

    // Then the answer names the capture directory, and so does the termination task's log
    let captures = world.captures_taken_of(&world.on_a);
    assert_eq!(captures.len(), 1, "{captures:?}");
    assert_eq!(PathBuf::from(&answer.capture_path), captures[0]);
    let task = world
        .termination_task_of(&world.on_a)
        .await
        .expect("a terminate_session task of the session");
    let log: Vec<String> = task
        .log()
        .expect("a line log")
        .tail(100)
        .lines
        .into_iter()
        .map(|l| l.text)
        .collect();
    assert!(
        log.iter().any(|line| line.contains(&answer.capture_path)),
        "no log line names {}: {log:?}",
        answer.capture_path
    );
}

#[tokio::test]
async fn an_agent_that_exits_on_sigterm_is_never_captured() {
    // Given a session whose agent exits on SIGTERM
    let world = a_world_with_a_grace_of(20).await;
    let _agent = world.a.daemon.holds_a_main_agent(&world.on_a).await;

    // When the home session terminates it
    let answer = world.terminates(&world.on_a).await;

    // Then nothing was captured, and the answer names no capture
    assert_eq!(answer.outcome, "EXITED_ON_SIGTERM");
    assert!(answer.capture_path.is_empty(), "{}", answer.capture_path);
    assert!(world.captures_taken_of(&world.on_a).is_empty());
}
