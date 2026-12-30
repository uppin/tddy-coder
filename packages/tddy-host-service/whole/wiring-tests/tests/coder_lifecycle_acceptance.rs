//! A Coder workspace's lifecycle: its state read over REST (a fake `CoderWorkspaceApi`), start and
//! stop run as kept `host`-labelled tasks through a stub `coder` script whose output lands in the
//! task's log.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-coder-lifecycle.md

#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_credentials_api::api::SecretString;
use tddy_host_service::coder_lifecycle::CoderHostLifecycle;
use tddy_host_service::coder_rest::{CoderRestError, CoderWorkspaceApi, CoderWorkspaceDetail};
use tddy_host_service::coder_workspaces::CoderCredentials;
use tddy_host_service::host_lifecycle::{
    HostLifecycle, HostLifecycleCapabilities, HostLifecycleError, HostPower, LifecycleOp,
    HOST_START_TASK_KIND,
};
use tddy_remote_shell_api::api::CoderWorkspaceRef;
use tddy_task::{
    LogStream, OsLoggedProcesses, Retention, TaskHandle, TaskId, TaskRegistry, TaskStatus,
    LABEL_HOST,
};

const DEVBOX: &str = "laptop/coder/coder-3f1c9a52@coder.example.com/ada/devbox";
const DEADLINE: u64 = 1_796_409_000_000;
const WAIT: Duration = Duration::from_secs(30);

/// A deployment whose one workspace is in `status` / `transition`, with an optional deadline.
struct AWorkspaceThatIs {
    detail: Mutex<CoderWorkspaceDetail>,
}

fn a_workspace_that_is(
    status: &str,
    transition: &str,
    deadline: Option<u64>,
) -> Arc<AWorkspaceThatIs> {
    Arc::new(AWorkspaceThatIs {
        detail: Mutex::new(CoderWorkspaceDetail {
            id: "0f7e2b8c-1b7a-4b6e-9a11-3c2d1e0f9a88".to_string(),
            owner: "ada".to_string(),
            name: "devbox".to_string(),
            build_status: status.to_string(),
            build_transition: transition.to_string(),
            deadline_unix_ms: deadline,
            max_deadline_unix_ms: None,
            ttl_ms: deadline.map(|_| 8 * 60 * 60 * 1000),
        }),
    })
}

#[async_trait]
impl CoderWorkspaceApi for AWorkspaceThatIs {
    async fn workspace(
        &self,
        _credentials: &CoderCredentials,
        owner: &str,
        name: &str,
    ) -> Result<CoderWorkspaceDetail, CoderRestError> {
        let detail = self.detail.lock().unwrap().clone();
        if (owner, name) == (detail.owner.as_str(), detail.name.as_str()) {
            Ok(detail)
        } else {
            Err(CoderRestError::NotFound(format!("{owner}/{name}")))
        }
    }
}

/// A stub `coder` executable running `body` (a POSIX shell script body).
fn a_coder_cli(dir: &Path, body: &str) -> PathBuf {
    let path = dir.join("coder");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("write the stub");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
        .expect("chmod the stub");
    path
}

fn the_devbox(api: Arc<AWorkspaceThatIs>, coder_cli: PathBuf) -> CoderHostLifecycle {
    CoderHostLifecycle::new(
        DEVBOX,
        CoderWorkspaceRef {
            owner: "ada".to_string(),
            name: "devbox".to_string(),
            agent: None,
        },
        CoderCredentials::new(
            "https://coder.example.com",
            SecretString::new("session-token-ada".to_string()),
        ),
        api,
        coder_cli,
        Arc::new(OsLoggedProcesses),
        "laptop",
    )
}

async fn the_task(registry: &TaskRegistry, task_id: &TaskId) -> Arc<TaskHandle> {
    registry.get(task_id).await.expect("the task is registered")
}

async fn wait_terminal(handle: &TaskHandle) -> TaskStatus {
    let mut status = handle.status_watch();
    tokio::time::timeout(WAIT, async {
        loop {
            if status.borrow().is_terminal() {
                return status.borrow().clone();
            }
            status.changed().await.expect("status channel open");
        }
    })
    .await
    .expect("the task ends")
}

fn log_texts(handle: &TaskHandle, stream: LogStream) -> Vec<String> {
    handle
        .log()
        .expect("the task has a line log")
        .read(0, 1_000)
        .lines
        .into_iter()
        .filter(|l| l.stream == stream)
        .map(|l| l.text)
        .collect()
}

#[tokio::test]
async fn a_running_coder_workspace_reports_running_its_deadline_and_its_operations() {
    // Given
    let bin = tempfile::tempdir().expect("tempdir");
    let devbox = the_devbox(
        a_workspace_that_is("running", "start", Some(DEADLINE)),
        a_coder_cli(bin.path(), "exit 0"),
    );

    // When
    let state = devbox.state().await.expect("the state is read");

    // Then
    assert_eq!(state.host_id, DEVBOX);
    assert_eq!(state.power, HostPower::Running);
    assert_eq!(state.shutdown_at_unix_ms, Some(DEADLINE));
    // #host-roster 7/10 serves the three schedule operations for Coder, so they are advertised too.
    assert_eq!(
        state.capabilities,
        HostLifecycleCapabilities {
            set_shutdown: true,
            extend_shutdown: true,
            cancel_shutdown: true,
            ..HostLifecycleCapabilities::START_STOP
        }
    );
}

#[tokio::test]
async fn starting_a_stopped_workspace_returns_a_kept_task_whose_log_carries_the_cli_output() {
    // Given
    let bin = tempfile::tempdir().expect("tempdir");
    let devbox = the_devbox(
        a_workspace_that_is("stopped", "stop", None),
        a_coder_cli(
            bin.path(),
            "echo \"coder $*\"; echo '==> ⧗ Queued'; echo 'Workspace ada/devbox is running'",
        ),
    );
    let registry = TaskRegistry::new();

    // When
    let started = devbox
        .start(&registry, "orchestrator-1")
        .await
        .expect("the start is accepted");
    let task = the_task(&registry, &started.task_id).await;
    let end = wait_terminal(&task).await;

    // Then
    assert_eq!(started.daemon_instance_id, "laptop");
    assert_eq!(task.kind, HOST_START_TASK_KIND);
    assert_eq!(task.session_id, "orchestrator-1");
    assert_eq!(task.labels().get(LABEL_HOST), Some(DEVBOX));
    assert_eq!(task.retention(), Retention::Kept);
    assert_eq!(
        log_texts(&task, LogStream::Stdout),
        vec![
            "coder start ada/devbox",
            "==> ⧗ Queued",
            "Workspace ada/devbox is running"
        ]
    );
    assert_eq!(end, TaskStatus::Completed { exit_code: Some(0) });
}

#[tokio::test]
async fn stopping_a_running_workspace_runs_coder_stop_without_a_prompt() {
    // Given
    let bin = tempfile::tempdir().expect("tempdir");
    let devbox = the_devbox(
        a_workspace_that_is("running", "start", Some(DEADLINE)),
        a_coder_cli(bin.path(), "echo \"coder $*\""),
    );
    let registry = TaskRegistry::new();

    // When
    let started = devbox
        .stop(&registry, "orchestrator-1")
        .await
        .expect("the stop is accepted");
    let task = the_task(&registry, &started.task_id).await;
    wait_terminal(&task).await;

    // Then
    assert_eq!(
        log_texts(&task, LogStream::Stdout),
        vec!["coder stop -y ada/devbox"]
    );
}

#[tokio::test]
async fn a_coder_cli_that_exits_non_zero_ends_the_task_with_its_exit_code_and_its_stderr_readable()
{
    // Given
    let bin = tempfile::tempdir().expect("tempdir");
    let devbox = the_devbox(
        a_workspace_that_is("stopped", "stop", None),
        a_coder_cli(
            bin.path(),
            "echo 'error: quota exceeded for template \"devbox\"' >&2; exit 1",
        ),
    );
    let registry = TaskRegistry::new();

    // When
    let started = devbox
        .start(&registry, "orchestrator-1")
        .await
        .expect("the start is accepted");
    let task = the_task(&registry, &started.task_id).await;
    let end = wait_terminal(&task).await;

    // Then
    assert_eq!(end, TaskStatus::Completed { exit_code: Some(1) });
    assert_eq!(
        log_texts(&task, LogStream::Stderr),
        vec!["error: quota exceeded for template \"devbox\""]
    );
}

#[tokio::test]
async fn starting_a_running_workspace_is_refused_as_not_applicable() {
    // Given
    let bin = tempfile::tempdir().expect("tempdir");
    let devbox = the_devbox(
        a_workspace_that_is("running", "start", Some(DEADLINE)),
        a_coder_cli(bin.path(), "exit 0"),
    );
    let registry = TaskRegistry::new();

    // When
    let refused = devbox
        .start(&registry, "orchestrator-1")
        .await
        .expect_err("already running");

    // Then
    assert!(
        matches!(
            refused,
            HostLifecycleError::NotApplicable {
                op: LifecycleOp::Start,
                ..
            }
        ),
        "got {refused:?}"
    );
    assert!(registry.list().await.is_empty(), "no task was started");
}

#[tokio::test]
async fn the_start_task_runs_coder_with_only_the_deployment_url_and_token_in_its_environment() {
    // Given — a stub that prints its whole environment
    let bin = tempfile::tempdir().expect("tempdir");
    let devbox = the_devbox(
        a_workspace_that_is("stopped", "stop", None),
        a_coder_cli(bin.path(), "env"),
    );
    let registry = TaskRegistry::new();

    // When
    let started = devbox
        .start(&registry, "orchestrator-1")
        .await
        .expect("the start is accepted");
    let task = the_task(&registry, &started.task_id).await;
    wait_terminal(&task).await;

    // Then — the deployment and token are there; nothing of the test process leaked in
    let environment = log_texts(&task, LogStream::Stdout);
    assert!(
        environment.contains(&"CODER_URL=https://coder.example.com".to_string()),
        "{environment:?}"
    );
    assert!(
        environment.contains(&"CODER_SESSION_TOKEN=session-token-ada".to_string()),
        "{environment:?}"
    );
    let leaked: Vec<&String> = environment
        .iter()
        .filter(|line| line.starts_with("CARGO_"))
        .collect();
    assert!(
        leaked.is_empty(),
        "the test process's environment leaked in: {leaked:?}"
    );
}
