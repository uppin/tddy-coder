//! Acceptance: `TerminateSession` does what the web UI's Terminate does — SIGTERM to the session's
//! process — and leaves its record, worktree and branch in place, on its own host or another
//! (`#start-parity` 7/9).
//!
//! A session's process is stood in for by the main agent the daemon holds for it, which is what
//! `SignalSession` reaches.
//!
//! Feature doc: docs/ft/daemon/project-concept.md § Project-home tools.
//! Changeset: docs/dev/1-WIP/2026-10-25-start-parity-terminate.md

mod support;

use std::sync::Arc;

use support::{
    a_host, a_workspace_in, git_stdout, Host, InProcessPeers, HOST_A, HOST_B, OTHER_PROJECT,
    THIS_PROJECT,
};
use tddy_rpc::Request;
use tddy_service::proto::exec_tools::{ExecToolService, ExecuteToolRequest, ExecuteToolResponse};
use tddy_session_lifecycle::test_util::TEST_TOKEN;

struct World {
    a: Host,
    b: Host,
    home: String,
    on_a: String,
    on_b: String,
    foreign_on_a: String,
}

async fn a_world() -> World {
    let peers = Arc::new(InProcessPeers::default());
    let a = a_host(HOST_A, &peers);
    let b = a_host(HOST_B, &peers);
    let home = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    a.make_project_home(&home);
    let on_a = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    let on_b = a_workspace_in(&b.daemon, THIS_PROJECT).await;
    let foreign_on_a = a_workspace_in(&a.daemon, OTHER_PROJECT).await;
    World {
        a,
        b,
        home,
        on_a,
        on_b,
        foreign_on_a,
    }
}

/// The main agent the daemon holds for a session, a stub that records the signal it receives.
struct StandIn {
    main: tddy_session_lifecycle::test_util::HeldMain,
    host_daemon: Arc<tddy_daemon_rpc::test_util::TestDaemon>,
    session_id: String,
}

impl StandIn {
    /// The signal the agent received, waiting a few seconds for it: `SIGTERM` for the `TERM` it
    /// records, `None` when it received none.
    async fn exit_signal(&self) -> Option<i32> {
        match self.main.signal_received().await.as_deref() {
            Some("TERM") => Some(libc::SIGTERM),
            _ => None,
        }
    }

    /// Whether the daemon still holds the agent.
    async fn is_held(&self) -> bool {
        self.host_daemon.serves_a_main_for(&self.session_id).await
    }
}

/// `session_id`'s main agent, held by `host`'s daemon: the session is running.
async fn a_running_process_for(host: &Host, session_id: &str) -> StandIn {
    let main = host.daemon.holds_a_main_agent(session_id).await;
    StandIn {
        main,
        host_daemon: Arc::clone(&host.daemon),
        session_id: session_id.to_string(),
    }
}

impl World {
    async fn home_calls(&self, tool: &str, args: serde_json::Value) -> ExecuteToolResponse {
        self.a
            .daemon
            .execute_tool(Request::direct(ExecuteToolRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: self.home.clone(),
                tool_name: tool.to_string(),
                args_json: args.to_string(),
                daemon_instance_id: String::new(),
                conversation_id: String::new(),
            }))
            .await
            .unwrap_or_else(|s| panic!("{tool} is served to the home session: {s}"))
            .into_inner()
    }
}

#[tokio::test]
async fn terminate_sends_sigterm_and_keeps_the_record_worktree_and_branch() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a session of the project with a running process
    let world = a_world().await;
    let process = a_running_process_for(&world.a, &world.on_a).await;
    let worktree = world.a.worktree_of(&world.on_a);
    let branch = git_stdout(&worktree, &["rev-parse", "--abbrev-ref", "HEAD"]);

    // When the home session terminates it
    let terminated = world
        .home_calls(
            "TerminateSession",
            serde_json::json!({ "session_id": world.on_a }),
        )
        .await;

    // Then its process got SIGTERM, and its record, worktree and branch are all still there
    assert!(!terminated.is_error, "{}", terminated.error_message);
    assert_eq!(process.exit_signal().await, Some(libc::SIGTERM));
    assert!(tddy_core::session_lifecycle::unified_session_dir_path(
        world.a.sessions.path(),
        &world.on_a
    )
    .is_dir());
    assert!(worktree.is_dir());
    assert_eq!(
        git_stdout(&worktree, &["rev-parse", "--abbrev-ref", "HEAD"]),
        branch
    );
}

#[tokio::test]
async fn terminating_a_session_whose_process_has_ended_is_an_error_saying_so() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a session whose process has already ended
    let world = a_world().await;
    let process = a_running_process_for(&world.a, &world.on_a).await;
    world.a.daemon.stops_holding(&world.on_a).await;
    drop(process);

    // When
    let refused = world
        .home_calls(
            "TerminateSession",
            serde_json::json!({ "session_id": world.on_a }),
        )
        .await;

    // Then
    assert!(refused.is_error);
    assert!(
        refused.error_message.contains("no running agent"),
        "{}",
        refused.error_message
    );
}

#[tokio::test]
async fn a_session_of_another_project_is_refused_and_left_running() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a running session of another project
    let world = a_world().await;
    let process = a_running_process_for(&world.a, &world.foreign_on_a).await;

    // When
    let refused = world
        .home_calls(
            "TerminateSession",
            serde_json::json!({ "session_id": world.foreign_on_a }),
        )
        .await;

    // Then
    assert!(refused.is_error);
    assert!(
        refused.error_message.contains("another project"),
        "{}",
        refused.error_message
    );
    assert!(process.is_held().await, "the process still runs");
}

#[tokio::test]
async fn terminate_stops_a_session_on_another_host() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a running session of the project on host-b
    let world = a_world().await;
    let process = a_running_process_for(&world.b, &world.on_b).await;

    // When the home session terminates it, naming host-b
    let terminated = world
        .home_calls(
            "TerminateSession",
            serde_json::json!({ "session_id": world.on_b, "daemon_instance_id": HOST_B }),
        )
        .await;

    // Then host-b's process got SIGTERM
    assert!(!terminated.is_error, "{}", terminated.error_message);
    assert_eq!(process.exit_signal().await, Some(libc::SIGTERM));
}

// ── #hard-stop 1/5: a stop escalates to SIGKILL, as a termination task ────────────────────────────
//
// PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-terminate-task.md

use std::time::{Duration, Instant};

use support::a_host_configured;
use tddy_session_lifecycle::test_util::{test_config, StandInTemperament};
use tddy_task::{Retention, TaskHandle};

/// [`a_world`] whose host-a gives a stopped agent `grace_secs` after SIGTERM.
async fn a_world_with_a_grace_of(grace_secs: u64) -> World {
    let peers = Arc::new(InProcessPeers::default());
    let mut config = test_config();
    config.session_stop.grace_secs = grace_secs;
    let a = a_host_configured(HOST_A, &peers, config);
    let b = a_host(HOST_B, &peers);
    let home = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    a.make_project_home(&home);
    let on_a = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    let on_b = a_workspace_in(&b.daemon, THIS_PROJECT).await;
    let foreign_on_a = a_workspace_in(&a.daemon, OTHER_PROJECT).await;
    World {
        a,
        b,
        home,
        on_a,
        on_b,
        foreign_on_a,
    }
}

/// What the `TerminateSession` tool answered: the termination task and how the agent ended.
struct TerminateAnswer {
    task_id: String,
    outcome: String,
    /// The capture taken before the kill (`#hard-stop` 2/5); empty when none was.
    capture_path: String,
}

impl World {
    /// The home session terminates `session_id` on host-a, and reads the tool's answer.
    async fn terminates(&self, session_id: &str) -> TerminateAnswer {
        let answer = self
            .home_calls(
                "TerminateSession",
                serde_json::json!({ "session_id": session_id }),
            )
            .await;
        assert!(!answer.is_error, "{}", answer.error_message);
        let json: serde_json::Value =
            serde_json::from_str(&answer.result_json).expect("the tool answers JSON");
        TerminateAnswer {
            task_id: json["task_id"].as_str().unwrap_or_default().to_string(),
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
}

#[tokio::test]
async fn terminate_kills_an_agent_that_ignores_sigterm_once_the_grace_has_passed() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a session whose agent ignores SIGTERM, on a host whose grace is one second
    let world = a_world_with_a_grace_of(1).await;
    let agent = world
        .a
        .daemon
        .holds_a_main_agent_that(&world.on_a, StandInTemperament::IgnoresSigterm)
        .await;

    // When the home session terminates it
    let answer = world.terminates(&world.on_a).await;

    // Then the answer comes once the agent has been killed after its grace
    assert_eq!(answer.outcome, "KILLED_AFTER_GRACE");
    assert!(
        !agent.is_running(),
        "the stop answered while the agent was still running"
    );
}

#[tokio::test]
async fn terminate_answers_as_soon_as_an_agent_that_honours_sigterm_has_exited() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a session whose agent exits on SIGTERM, on a host whose grace is twenty seconds
    let world = a_world_with_a_grace_of(20).await;
    let agent = world.a.daemon.holds_a_main_agent(&world.on_a).await;

    // When the home session terminates it
    let started = Instant::now();
    let answer = world.terminates(&world.on_a).await;

    // Then the agent got SIGTERM, and the answer did not wait for the grace
    assert_eq!(answer.outcome, "EXITED_ON_SIGTERM");
    assert_eq!(agent.signal_received().await.as_deref(), Some("TERM"));
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "the stop of an agent that exited at once took {:?}",
        started.elapsed()
    );
}

#[tokio::test]
async fn terminate_kills_every_process_in_the_agents_own_group() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given an agent that ignores SIGTERM and runs a child in its own group that ignores it too
    let world = a_world_with_a_grace_of(1).await;
    let agent = world
        .a
        .daemon
        .holds_a_main_agent_that(
            &world.on_a,
            StandInTemperament::IgnoresSigtermWithAChildInItsGroup,
        )
        .await;
    assert!(agent.group_child_is_running(), "the stub started its child");

    // When the home session terminates it
    let answer = world.terminates(&world.on_a).await;

    // Then the child died with the agent
    assert_eq!(answer.outcome, "KILLED_AFTER_GRACE");
    assert!(
        !agent.group_child_is_running(),
        "a process in the agent's own group outlived the stop"
    );
}

#[tokio::test]
async fn terminate_runs_as_a_kept_terminate_session_task_whose_log_names_each_step() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a session whose agent ignores SIGTERM
    let world = a_world_with_a_grace_of(1).await;
    let _agent = world
        .a
        .daemon
        .holds_a_main_agent_that(&world.on_a, StandInTemperament::IgnoresSigterm)
        .await;

    // When the home session terminates it
    let answer = world.terminates(&world.on_a).await;

    // Then the stop ran as the kept terminate_session task the answer names, labelled as a
    // terminate, whose log tells the SIGTERM, the grace running out and the SIGKILL apart
    let task = world
        .termination_task_of(&world.on_a)
        .await
        .expect("a terminate_session task of the session");
    assert_eq!(task.id.0, answer.task_id);
    assert_eq!(task.retention(), Retention::Kept);
    assert_eq!(task.labels().get("stop_cause"), Some("terminate"));
    let log = task.log().expect("a termination task has a line log");
    let text: Vec<String> = log.tail(50).lines.into_iter().map(|l| l.text).collect();
    for step in ["SIGTERM", "grace", "SIGKILL"] {
        assert!(
            text.iter().any(|line| line.contains(step)),
            "no log line names {step}: {text:?}"
        );
    }
}

#[tokio::test]
async fn cancelling_a_termination_task_kills_the_agent_at_once() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given an agent that ignores SIGTERM, on a host whose grace is a minute, being terminated
    let world = Arc::new(a_world_with_a_grace_of(60).await);
    let agent = world
        .a
        .daemon
        .holds_a_main_agent_that(&world.on_a, StandInTemperament::IgnoresSigterm)
        .await;
    let terminating = {
        let world = Arc::clone(&world);
        tokio::spawn(async move { world.terminates(&world.on_a).await })
    };
    let mut events = world.a.daemon.connection().task_registry().subscribe_list();
    let task = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Some(task) = world.termination_task_of(&world.on_a).await {
                break task;
            }
            events
                .recv()
                .await
                .expect("the registry announces the task");
        }
    })
    .await
    .expect("the stop runs as a terminate_session task");

    // When the termination task is cancelled
    let cancelled_at = Instant::now();
    world
        .a
        .daemon
        .connection()
        .task_registry()
        .cancel_task(&task.id)
        .await;
    let answer = terminating.await.expect("the terminate call finishes");

    // Then the agent was killed at once, not at the end of its minute
    assert_eq!(answer.outcome, "KILLED_ON_CANCEL");
    assert!(cancelled_at.elapsed() < Duration::from_secs(10));
    assert!(!agent.is_running());
}

// ── #hard-stop 2/5: an agent that outlives its grace is captured before it is killed ──────────────
//
// PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-freeze-capture.md

use std::path::PathBuf;

use tddy_agent_launch::terminate_capture::FREEZE_CAPTURES_DIR;
use tddy_process_capture::{read_summary, PS_FILE};

impl World {
    /// The captures directory of `session_id` on host-a.
    fn captures_of(&self, session_id: &str) -> PathBuf {
        tddy_core::session_lifecycle::unified_session_dir_path(self.a.sessions.path(), session_id)
            .join(FREEZE_CAPTURES_DIR)
    }

    /// Every capture directory taken of `session_id` on host-a.
    fn captures_taken_of(&self, session_id: &str) -> Vec<PathBuf> {
        match std::fs::read_dir(self.captures_of(session_id)) {
            Ok(entries) => entries.map(|e| e.unwrap().path()).collect(),
            Err(_) => Vec::new(),
        }
    }
}

#[tokio::test]
async fn an_agent_still_alive_after_its_grace_is_captured_before_it_is_killed() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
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
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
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
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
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
