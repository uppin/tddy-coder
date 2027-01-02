//! The task tools over the daemon's task registry: scoped to the caller's own tasks, its children's
//! and its roster hosts' start/stop tasks; reading by tail and offset; waiting with a timeout;
//! cancelling within the scope; grepping; and forwarding a call that names another daemon.
//!
//! A tempdir sessions dir (children by `changeset.yaml`), a fake roster, a recording peer; no
//! transport.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-task-tools.md

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use serde_json::{json, Value};
use tddy_changeset_api::api::store::write_changeset_on;
use tddy_changeset_format::changeset::Changeset;
use tddy_changeset_format::session_lifecycle::unified_session_dir_path;
use tddy_daemon_rpc::exec_tool::task_tools::{
    DaemonTaskTools, RosterHostIds, SessionTaskScope, TaskToolPeers,
};
use tddy_task_api::api::{
    Retention, TaskBody, TaskContext, TaskHandle, TaskLabels, TaskSpec, TaskStatus, Tasks,
    LABEL_HOST,
};
use tddy_task_contract::MemTasks;
use tddy_task_handle::task_log::LogStream;
use tddy_tool_engine_contract::ToolOutcome;
use tddy_tool_engine_session_tools::task_tools::{
    execute_task_tool, CANCEL_TASK, GREP_TASK_OUTPUT, LIST_TASKS, READ_TASK_OUTPUT, WAIT_FOR_TASK,
};
use tddy_worktree_service_rules::session_target::HomeCaller;

const ORCHESTRATOR: &str = "orchestrator-1";
const DEVBOX: &str = "laptop/coder/coder-3f1c9a52@coder.example.com/ada/devbox";
const WAIT: Duration = Duration::from_secs(30);

/// Writes `lines` and completes with exit 0, or — `then_wait` — runs until cancelled.
struct WritesLines {
    lines: Vec<String>,
    then_wait: bool,
}

#[async_trait]
impl TaskBody for WritesLines {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        let log = ctx.log().expect("spawned with a log");
        for line in self.lines {
            log.append(LogStream::Stdout, &line);
        }
        if self.then_wait {
            ctx.cancel_token().cancelled().await;
            return TaskStatus::Cancelled;
        }
        TaskStatus::Completed { exit_code: Some(0) }
    }
}

/// The orchestrator's roster holds the devbox.
struct TheDevboxIsOnTheRoster;

#[async_trait]
impl RosterHostIds for TheDevboxIsOnTheRoster {
    async fn host_ids(&self, session_id: &str) -> Vec<String> {
        if session_id == ORCHESTRATOR {
            vec![DEVBOX.to_string()]
        } else {
            Vec::new()
        }
    }
}

/// Records forwarded calls and answers each with `{"forwarded": true}`.
#[derive(Default)]
struct APeer {
    calls: Mutex<Vec<(String, String, String)>>,
}

#[async_trait]
impl TaskToolPeers for APeer {
    async fn forward(
        &self,
        daemon_instance_id: &str,
        _home: &HomeCaller,
        tool_name: &str,
        args_json: &str,
    ) -> ToolOutcome {
        self.calls.lock().unwrap().push((
            daemon_instance_id.to_string(),
            tool_name.to_string(),
            args_json.to_string(),
        ));
        ToolOutcome {
            result_json: json!({ "forwarded": true }).to_string(),
            is_error: false,
            error_message: String::new(),
            job_id: String::new(),
            job_running: false,
        }
    }
}

struct AWorld {
    base: tempfile::TempDir,
    registry: MemTasks,
    peer: Arc<APeer>,
}

fn a_world() -> AWorld {
    let base = tempfile::tempdir().expect("tempdir");
    for (session, orchestrator) in [
        (ORCHESTRATOR, None),
        ("child-a", Some(ORCHESTRATOR)),
        ("stranger", None),
    ] {
        let dir = unified_session_dir_path(base.path(), session);
        std::fs::create_dir_all(&dir).expect("session dir");
        if let Some(orchestrator) = orchestrator {
            write_changeset_on(
                &tddy_fs_testing::DiskFs,
                &dir,
                &Changeset {
                    orchestrator_session_id: Some(orchestrator.to_string()),
                    ..Default::default()
                },
            )
            .expect("changeset");
        }
    }
    AWorld {
        base,
        registry: MemTasks::new(),
        peer: Arc::new(APeer::default()),
    }
}

impl AWorld {
    fn tools(&self) -> DaemonTaskTools {
        DaemonTaskTools::new(
            Arc::new(self.registry.clone()),
            Arc::new(SessionTaskScope::new(
                tddy_fs_testing::disk_fs(),
                self.base.path().to_path_buf(),
                Arc::new(TheDevboxIsOnTheRoster),
            )),
            "laptop",
        )
        .with_peers(self.peer.clone())
    }

    async fn a_task(
        &self,
        session: &str,
        kind: &str,
        host: Option<&str>,
        lines: Vec<String>,
        then_wait: bool,
    ) -> Arc<TaskHandle> {
        let mut labels = TaskLabels::default();
        if let Some(host) = host {
            labels.0.insert(LABEL_HOST.to_string(), host.to_string());
        }
        let handle = self
            .registry
            .spawn_with(
                Box::new(WritesLines {
                    lines: lines.clone(),
                    then_wait,
                }),
                TaskSpec {
                    kind: kind.to_string(),
                    session_id: session.to_string(),
                    labels,
                    retention: Retention::Kept,
                    with_log: true,
                    ..Default::default()
                },
            )
            .await;
        let log = handle.log().expect("a log");
        tokio::time::timeout(WAIT, async {
            while log.next_offset() < lines.len() as u64 {
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .expect("the lines are written");
        handle
    }
}

fn the_orchestrator() -> HomeCaller {
    HomeCaller {
        session_id: ORCHESTRATOR.to_string(),
        project_id: "tddy-coder".to_string(),
    }
}

async fn call(tools: &DaemonTaskTools, tool: &str, args: Value) -> ToolOutcome {
    execute_task_tool(tools, &the_orchestrator(), tool, &args.to_string()).await
}

fn answer(outcome: &ToolOutcome) -> Value {
    assert!(
        !outcome.is_error,
        "the tool answered an error: {}",
        outcome.error_message
    );
    serde_json::from_str(&outcome.result_json).expect("a JSON answer")
}

fn lines(count: usize) -> Vec<String> {
    (0..count).map(|n| format!("line {n}")).collect()
}

#[tokio::test]
async fn list_tasks_shows_own_child_and_roster_host_lifecycle_tasks_and_hides_an_unrelated_sessions_task(
) {
    // Given
    let world = a_world();
    let own = world
        .a_task(ORCHESTRATOR, "shell", None, vec![], false)
        .await;
    let child = world.a_task("child-a", "shell", None, vec![], false).await;
    let devbox_start = world
        .a_task("stranger", "host_start", Some(DEVBOX), vec![], false)
        .await;
    let unrelated = world.a_task("stranger", "shell", None, vec![], false).await;
    let unrelated_on_the_devbox = world
        .a_task("stranger", "shell", Some(DEVBOX), vec![], false)
        .await;

    // When
    let listed = answer(&call(&world.tools(), LIST_TASKS, json!({})).await);

    // Then
    let mut ids: Vec<String> = listed["tasks"]
        .as_array()
        .expect("tasks")
        .iter()
        .map(|t| t["task_id"].as_str().expect("an id").to_string())
        .collect();
    ids.sort();
    let mut expected = vec![
        own.id.0.clone(),
        child.id.0.clone(),
        devbox_start.id.0.clone(),
    ];
    expected.sort();
    assert_eq!(ids, expected);
    assert!(!ids.contains(&unrelated.id.0) && !ids.contains(&unrelated_on_the_devbox.id.0));
}

#[tokio::test]
async fn read_task_output_with_tail_answers_the_last_lines_and_the_next_offset() {
    // Given
    let world = a_world();
    let task = world
        .a_task(ORCHESTRATOR, "shell", None, lines(100), false)
        .await;

    // When
    let read = answer(
        &call(
            &world.tools(),
            READ_TASK_OUTPUT,
            json!({ "task_id": task.id.0, "tail": 20 }),
        )
        .await,
    );

    // Then
    let texts: Vec<&str> = read["lines"]
        .as_array()
        .expect("lines")
        .iter()
        .map(|l| l["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts.len(), 20);
    assert_eq!(texts.first(), Some(&"line 80"));
    assert_eq!(read["next_offset"], json!(100));
}

#[tokio::test]
async fn read_task_output_from_an_offset_pages_forward() {
    // Given
    let world = a_world();
    let task = world
        .a_task(ORCHESTRATOR, "shell", None, lines(10), false)
        .await;

    // When
    let read = answer(
        &call(
            &world.tools(),
            READ_TASK_OUTPUT,
            json!({ "task_id": task.id.0, "from_offset": 3, "limit": 2 }),
        )
        .await,
    );

    // Then
    let offsets: Vec<u64> = read["lines"]
        .as_array()
        .expect("lines")
        .iter()
        .map(|l| l["offset"].as_u64().unwrap())
        .collect();
    assert_eq!(offsets, vec![3, 4]);
}

#[tokio::test]
async fn wait_for_task_answers_the_end_state_and_last_lines_when_the_task_ends() {
    // Given — a task that runs until it is cancelled
    let world = a_world();
    let task = world
        .a_task(
            "child-a",
            "host_stop",
            None,
            vec!["stopping".to_string()],
            true,
        )
        .await;
    let tools = world.tools();
    let registry = world.registry.clone();
    let id = task.id.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(200)).await;
        registry.cancel_task(&id).await;
    });

    // When
    let waited = answer(
        &call(
            &tools,
            WAIT_FOR_TASK,
            json!({ "task_id": task.id.0, "timeout_ms": 30_000 }),
        )
        .await,
    );

    // Then
    assert_eq!(waited["finished"], json!(true));
    assert_eq!(waited["task"]["status"], json!("cancelled"));
    assert_eq!(waited["last_lines"][0]["text"], json!("stopping"));
}

#[tokio::test]
async fn wait_for_task_answers_still_running_with_the_offset_when_it_times_out() {
    // Given
    let world = a_world();
    let task = world
        .a_task(ORCHESTRATOR, "host_start", None, lines(3), true)
        .await;

    // When
    let waited = answer(
        &call(
            &world.tools(),
            WAIT_FOR_TASK,
            json!({ "task_id": task.id.0, "timeout_ms": 100 }),
        )
        .await,
    );

    // Then
    assert_eq!(waited["finished"], json!(false));
    assert_eq!(waited["next_offset"], json!(3));
    world.registry.cancel_task(&task.id).await;
}

#[tokio::test]
async fn cancel_task_outside_the_callers_scope_is_refused_naming_the_task() {
    // Given
    let world = a_world();
    let unrelated = world.a_task("stranger", "shell", None, vec![], true).await;

    // When
    let refused = call(
        &world.tools(),
        CANCEL_TASK,
        json!({ "task_id": unrelated.id.0 }),
    )
    .await;

    // Then
    assert!(refused.is_error, "refused");
    assert!(
        refused.error_message.contains(&unrelated.id.0)
            && refused
                .error_message
                .contains("not one of this session's tasks"),
        "{}",
        refused.error_message
    );
    assert_eq!(
        unrelated.status(),
        TaskStatus::Running,
        "the task was not cancelled"
    );
    world.registry.cancel_task(&unrelated.id).await;
}

#[tokio::test]
async fn grep_task_output_answers_matches_with_context_and_says_when_truncated() {
    // Given
    let world = a_world();
    let task = world
        .a_task(
            ORCHESTRATOR,
            "host_start",
            Some(DEVBOX),
            ["queued", "error: quota", "retry", "error: quota", "gave up"]
                .map(String::from)
                .to_vec(),
            false,
        )
        .await;

    // When
    let found = answer(
        &call(
            &world.tools(),
            GREP_TASK_OUTPUT,
            json!({ "task_id": task.id.0, "pattern": "quota", "context_lines": 1, "max_matches": 1 }),
        )
        .await,
    );

    // Then
    let first = &found["matches"][0];
    assert_eq!(first["offset"], json!(1));
    assert_eq!(first["before"][0]["text"], json!("queued"));
    assert_eq!(first["after"][0]["text"], json!("retry"));
    assert_eq!(found["truncated"], json!(true));
}

#[tokio::test]
async fn each_task_tool_reaches_a_task_on_another_daemon_with_daemon_instance_id() {
    // Given
    let world = a_world();
    let tools = world.tools();

    // When
    let mut answers = Vec::new();
    for (tool, args) in [
        (LIST_TASKS, json!({ "daemon_instance_id": "workstation-b" })),
        (
            READ_TASK_OUTPUT,
            json!({ "task_id": "t-on-b", "daemon_instance_id": "workstation-b" }),
        ),
        (
            WAIT_FOR_TASK,
            json!({ "task_id": "t-on-b", "daemon_instance_id": "workstation-b" }),
        ),
        (
            CANCEL_TASK,
            json!({ "task_id": "t-on-b", "daemon_instance_id": "workstation-b" }),
        ),
        (
            GREP_TASK_OUTPUT,
            json!({ "task_id": "t-on-b", "pattern": "x", "daemon_instance_id": "workstation-b" }),
        ),
    ] {
        answers.push(answer(
            &tools
                .run(&the_orchestrator(), tool, &args.to_string())
                .await,
        ));
    }

    // Then
    let calls = world.peer.calls.lock().unwrap().clone();
    let forwarded: Vec<(&str, &str)> = calls
        .iter()
        .map(|(daemon, tool, _)| (daemon.as_str(), tool.as_str()))
        .collect();
    assert_eq!(
        forwarded,
        vec![
            ("workstation-b", LIST_TASKS),
            ("workstation-b", READ_TASK_OUTPUT),
            ("workstation-b", WAIT_FOR_TASK),
            ("workstation-b", CANCEL_TASK),
            ("workstation-b", GREP_TASK_OUTPUT),
        ]
    );
    assert!(answers.iter().all(|a| a["forwarded"] == json!(true)));
}
