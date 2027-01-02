//! What the test spawner keeps of a real terminal, which the suites that run on it rely on.

#![cfg(unix)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tddy_pty_contract::{
    ExitCodeInOutput, PtyEnvBase, PtyExitHook, PtyReady, PtyRegistry, PtySpawnSpec,
    DEFAULT_TERM_COLS, DEFAULT_TERM_ROWS,
};
use tddy_pty_testing::a_pty_spawner;
use tddy_task_contract::{MemTasks, Tasks};
use tddy_task_handle::{TaskHandle, TaskStatus};
use tokio::sync::oneshot;

/// A safety net for a child to end, not a prediction of how long it takes.
const EXIT_DEADLINE: Duration = Duration::from_secs(10);

/// A spec running `/bin/sh -c script`.
fn a_shell_running(script: &str) -> PtySpawnSpec {
    PtySpawnSpec {
        argv: vec!["/bin/sh".to_string(), "-c".to_string(), script.to_string()],
        worktree_path: std::env::temp_dir(),
        session_id: "fixture-session".to_string(),
        terminal_id: "main".to_string(),
        kind: "sh".to_string(),
        env: Vec::new(),
        env_base: PtyEnvBase::Inherited,
        exit_code_in_output: None,
    }
}

struct ATerminal {
    tasks: MemTasks,
    registry: PtyRegistry,
    task: Arc<TaskHandle>,
    ready: Result<PtyReady, String>,
}

impl ATerminal {
    async fn spawned(spec: PtySpawnSpec, exit_hook: Option<PtyExitHook>) -> Self {
        let tasks = MemTasks::new();
        let registry = PtyRegistry::new();
        let (ready_tx, ready_rx) = oneshot::channel();
        let task = a_pty_spawner()
            .spawn_with_exit_hook(&tasks, &registry, spec, ready_tx, exit_hook)
            .await;
        let ready = ready_rx.await.expect("a ready signal");
        Self {
            tasks,
            registry,
            task,
            ready,
        }
    }

    async fn ended(&self) -> TaskStatus {
        let mut status = self.task.status_watch();
        let ended = tokio::time::timeout(EXIT_DEADLINE, status.wait_for(TaskStatus::is_terminal))
            .await
            .expect("the terminal ends")
            .expect("the status is watched")
            .clone();
        ended
    }

    fn output(&self) -> String {
        let capture = self.task.channel("0").expect("channel 0").capture_arc();
        let bytes = capture.lock().unwrap().buffered_bytes().to_vec();
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

/// A hook that records whether the terminal was still registered when it ran.
fn a_hook_watching(
    registry: &Arc<Mutex<Option<PtyRegistry>>>,
) -> (PtyExitHook, oneshot::Receiver<bool>) {
    let registry = Arc::clone(registry);
    let (seen_tx, seen_rx) = oneshot::channel();
    let hook: PtyExitHook = Box::new(move |task_id| {
        Box::pin(async move {
            let registry = registry.lock().unwrap().clone().expect("a registry");
            let _ = seen_tx.send(registry.get(&task_id).await.is_some());
        })
    });
    (hook, seen_rx)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_childs_output_and_exit_code_are_reported() {
    // Given a program that prints a line and exits with code 3
    let terminal = ATerminal::spawned(a_shell_running("echo from-the-child; exit 3"), None).await;

    // When it ends
    let status = terminal.ended().await;

    // Then its output was read before its status was reported
    assert_eq!(status, TaskStatus::Completed { exit_code: Some(3) });
    assert!(terminal.output().contains("from-the-child"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_missing_program_is_reported_on_the_ready_channel() {
    // Given a spec naming a program that is not there
    let mut spec = a_shell_running("true");
    spec.argv = vec!["/nonexistent/program".to_string()];

    // When it is spawned
    let terminal = ATerminal::spawned(spec, None).await;

    // Then the ready signal says the spawn failed, and the task failed
    let refusal = terminal.ready.as_ref().err().expect("a refusal");
    assert!(refusal.starts_with("spawn failed: "), "got {refusal}");
    assert!(matches!(terminal.ended().await, TaskStatus::Failed { .. }));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_ready_terminal_is_registered_and_sized() {
    // Given a running program
    let terminal = ATerminal::spawned(a_shell_running("read line"), None).await;

    // When it has signalled ready
    let control = terminal.registry.get(&terminal.task.id).await;

    // Then its control is registered, at the default size
    let control = control.expect("a registered terminal");
    let size = *control.current_size.lock().unwrap();
    assert_eq!(
        (size.rows, size.cols),
        (DEFAULT_TERM_ROWS, DEFAULT_TERM_COLS)
    );
    terminal.tasks.cancel_task(&terminal.task.id).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_exit_hook_runs_before_the_terminal_leaves_the_registry() {
    // Given a program with an exit hook that looks the terminal up
    let registry = Arc::new(Mutex::new(None));
    let (hook, still_registered) = a_hook_watching(&registry);
    let tasks = MemTasks::new();
    let ptys = PtyRegistry::new();
    *registry.lock().unwrap() = Some(ptys.clone());
    let (ready_tx, _ready_rx) = oneshot::channel();

    // When the program exits
    let task = a_pty_spawner()
        .spawn_with_exit_hook(&tasks, &ptys, a_shell_running("true"), ready_tx, Some(hook))
        .await;
    let still_registered = still_registered.await.expect("the hook runs");

    // Then the hook found it registered, and it is gone once the task has ended
    assert!(still_registered);
    let mut status = task.status_watch();
    status
        .wait_for(TaskStatus::is_terminal)
        .await
        .expect("the status is watched");
    assert!(ptys.get(&task.id).await.is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancel_kills_the_child_and_runs_the_hook() {
    // Given a program that ignores nothing and runs on
    let (ran_tx, ran) = oneshot::channel();
    let hook: PtyExitHook = Box::new(move |_| {
        Box::pin(async move {
            let _ = ran_tx.send(());
        })
    });
    let terminal = ATerminal::spawned(a_shell_running("sleep 60"), Some(hook)).await;
    let pid = terminal.ready.as_ref().expect("spawned").pid;

    // When its task is cancelled
    terminal.tasks.cancel_task(&terminal.task.id).await;
    let status = terminal.ended().await;

    // Then the hook ran and the process was signalled
    assert_eq!(status, TaskStatus::Cancelled);
    ran.await.expect("the hook runs");
    tokio::time::timeout(EXIT_DEADLINE, async {
        // SAFETY: signal 0 only asks whether the process exists.
        while unsafe { libc::kill(pid as i32, 0) } == 0 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the child is gone");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cleared_base_carries_the_spec_env_and_the_terminal_variables_alone() {
    // Given an agent's spec: a cleared base, one variable, and a terminal name of its own
    let mut spec = a_shell_running("env");
    spec.env_base = PtyEnvBase::Cleared;
    spec.env = vec![
        ("ROUTE".to_string(), "kept".to_string()),
        ("TERM".to_string(), "dumb".to_string()),
    ];

    // When the program prints its environment
    let terminal = ATerminal::spawned(spec, None).await;
    terminal.ended().await;

    // Then it sees the spec's variable and this terminal's description, and nothing inherited
    let output = terminal.output();
    assert!(output.contains("ROUTE=kept"), "{output}");
    assert!(output.contains("TERM=xterm-256color"), "{output}");
    assert!(!output.contains("HOME="), "{output}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_github_token_of_this_process_is_inherited() {
    // Given this process holding a GitHub token
    std::env::set_var("GH_TOKEN", "a-token-of-the-daemon");

    // When a user's terminal prints its environment
    let terminal = ATerminal::spawned(a_shell_running("env"), None).await;
    terminal.ended().await;

    // Then the token is not in it
    assert!(!terminal.output().contains("a-token-of-the-daemon"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_status_reported_in_the_output_is_read() {
    // Given a transport client that fails and names its command's status
    let mut spec = a_shell_running("echo 'Process exited with status 7'; exit 1");
    spec.exit_code_in_output = Some(ExitCodeInOutput {
        client_code: 1,
        marker: "Process exited with status ".to_string(),
    });

    // When it ends
    let terminal = ATerminal::spawned(spec, None).await;

    // Then the command's status is the terminal's
    assert_eq!(
        terminal.ended().await,
        TaskStatus::Completed { exit_code: Some(7) }
    );
}
