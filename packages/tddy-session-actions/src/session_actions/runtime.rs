//! Session action execution, on the injected `ActionRuntime` and `Tasks` ports.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use dashmap::DashMap;
use serde_json::{json, Value};
use tddy_actions_api::api::{
    action_spec_from_session_manifest, ActionRuntime, ActionSpec, SessionManifestFields,
};
use tddy_session_store_api::api::session_actions::SessionActionsError;
use tddy_task_api::api::{TaskHandle, TaskId, TaskStatus, Tasks, TasksFactory};

use super::invoke::finalize_invocation_record;
use super::manifest::ActionManifest;

fn tokio_runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("session action tokio runtime")
    })
}

pub fn block_on<F: Future>(f: F) -> F::Output {
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        return tokio::task::block_in_place(|| handle.block_on(f));
    }
    tokio_runtime().block_on(f)
}

/// The source of the task registries behind session actions, injected once by the program's
/// wiring: the daemon, the coder CLI, the tools CLI and the sandbox app each call
/// [`set_tasks_factory`] at startup, and the tests of the jobs API inject the port's fake.
static TASKS_FACTORY: OnceLock<Arc<dyn TasksFactory>> = OnceLock::new();

/// What runs a session action, injected by the same programs that inject [`TASKS_FACTORY`].
static ACTION_RUNTIME: OnceLock<Arc<dyn ActionRuntime>> = OnceLock::new();

/// Inject what runs session actions. The first registration wins, as for [`set_tasks_factory`].
pub fn set_action_runtime(runtime: Arc<dyn ActionRuntime>) {
    let _ = ACTION_RUNTIME.set(runtime);
}

/// The injected action runtime, or an error naming the wiring that was skipped.
fn action_runtime() -> Result<Arc<dyn ActionRuntime>, SessionActionsError> {
    ACTION_RUNTIME
        .get()
        .cloned()
        .ok_or(SessionActionsError::ActionRuntimeNotInjected)
}

/// The per-session task sources, keyed by canonical session dir: `wait` / `stop` reuse the one
/// `start` spawned the job on.
static SESSION_TASKS: OnceLock<DashMap<PathBuf, Arc<dyn Tasks>>> = OnceLock::new();

/// Inject the source of the task registries behind session actions. The first registration
/// wins: a second injection is a no-op, so a test suite that sets the fake once per test still
/// runs against the first one.
pub fn set_tasks_factory(factory: Arc<dyn TasksFactory>) {
    let _ = TASKS_FACTORY.set(factory);
}

/// The injected task source, or an error naming the wiring that was skipped.
fn tasks_factory() -> Result<Arc<dyn TasksFactory>, SessionActionsError> {
    TASKS_FACTORY
        .get()
        .cloned()
        .ok_or(SessionActionsError::TasksNotInjected)
}

/// Per-session task source for async jobs (`wait` / `stop` reuse the same one).
pub fn session_tasks(session_dir: &Path) -> Result<Arc<dyn Tasks>, SessionActionsError> {
    let key = session_dir
        .canonicalize()
        .unwrap_or_else(|_| session_dir.to_path_buf());
    let map = SESSION_TASKS.get_or_init(DashMap::new);
    if let Some(existing) = map.get(&key) {
        return Ok(existing.clone());
    }
    let tasks = tasks_factory()?.new_tasks();
    Ok(map.entry(key).or_insert(tasks).value().clone())
}

/// Build a session-action [`ActionSpec`] from a parsed manifest.
pub fn action_manifest_to_spec(m: &ActionManifest, working_dir: Option<PathBuf>) -> ActionSpec {
    action_spec_from_session_manifest(SessionManifestFields {
        version: m.version,
        id: m.id.clone(),
        summary: m.summary.clone(),
        architecture: m.architecture.clone(),
        command: m.command.clone(),
        input_schema: m.input_schema.clone(),
        output_schema: m.output_schema.clone(),
        result_kind: m.result_kind.clone(),
        output_path_arg: m.output_path_arg.clone(),
        working_dir,
    })
}

pub(crate) async fn spawn_manifest_task(
    tasks: &dyn Tasks,
    spec: ActionSpec,
    session_key: &str,
) -> Result<Arc<TaskHandle>, SessionActionsError> {
    action_runtime()?
        .spawn(tasks, spec, session_key.to_string())
        .await
        .map_err(|e| SessionActionsError::CommandSpawn {
            program: "session-action".into(),
            detail: e.to_string(),
        })
}

pub(crate) async fn wait_task_terminal(handle: &TaskHandle) {
    let mut rx = handle.status_watch();
    loop {
        if rx.borrow().is_terminal() {
            return;
        }
        if rx.changed().await.is_err() {
            return;
        }
    }
}

pub fn write_channel_logs(
    fs: &dyn tddy_fs_contract::Fs,
    handle: &TaskHandle,
    stdout_path: &Path,
    stderr_path: &Path,
) -> Result<(), SessionActionsError> {
    if let Some(ch) = handle.channel("stdout") {
        fs.write_atomic(stdout_path, &ch.replay_capture(), None)?;
    }
    if let Some(ch) = handle.channel("stderr") {
        fs.write_atomic(stderr_path, &ch.replay_capture(), None)?;
    }
    Ok(())
}

pub(crate) fn manifest_record_from_handle(
    manifest: &ActionManifest,
    handle: &TaskHandle,
) -> Result<Value, SessionActionsError> {
    let stdout = handle
        .channel("stdout")
        .map(|ch| String::from_utf8_lossy(&ch.replay_capture()).into_owned())
        .unwrap_or_default();
    let stderr = handle
        .channel("stderr")
        .map(|ch| String::from_utf8_lossy(&ch.replay_capture()).into_owned())
        .unwrap_or_default();
    let exit_code = match handle.status() {
        TaskStatus::Completed { exit_code } => exit_code.unwrap_or(-1),
        TaskStatus::Cancelled => -1,
        TaskStatus::Failed { .. } => -1,
        _ => -1,
    };
    let mut record = json!({
        "exit_code": exit_code,
        "stdout": stdout,
        "stderr": stderr,
    });
    finalize_invocation_record(manifest, &mut record)?;
    Ok(record)
}

/// Run a manifest synchronously on the injected [`ActionRuntime`].
pub fn run_manifest_blocking(
    manifest: &ActionManifest,
    working_dir: PathBuf,
) -> Result<Value, SessionActionsError> {
    let spec = action_manifest_to_spec(manifest, Some(working_dir));
    let tasks = tasks_factory()?.new_tasks();
    let handle = block_on(spawn_manifest_task(tasks.as_ref(), spec, &manifest.id))?;
    block_on(wait_task_terminal(&handle));
    manifest_record_from_handle(manifest, &handle)
}

/// Start a manifest asynchronously; returns the task handle and the session's task source.
pub fn start_manifest_async(
    session_dir: &Path,
    manifest: &ActionManifest,
    working_dir: PathBuf,
) -> Result<(Arc<TaskHandle>, Arc<dyn Tasks>), SessionActionsError> {
    let spec = action_manifest_to_spec(manifest, Some(working_dir));
    let tasks = session_tasks(session_dir)?;
    let handle = block_on(spawn_manifest_task(tasks.as_ref(), spec, &manifest.id))?;
    Ok((handle, tasks))
}

/// Schedule log mirroring once the task reaches a terminal state.
pub fn schedule_async_log_mirror(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    handle: Arc<TaskHandle>,
    stdout_path: PathBuf,
    stderr_path: PathBuf,
) {
    tokio_runtime().spawn(async move {
        wait_task_terminal(&handle).await;
        let _ = write_channel_logs(fs.as_ref(), &handle, &stdout_path, &stderr_path);
    });
}

/// Poll task status from the session's task source.
pub fn task_status_for_job(
    tasks: &dyn Tasks,
    task_id: &str,
) -> Result<Option<TaskStatus>, SessionActionsError> {
    Ok(block_on(async {
        tasks.get_by_str(task_id).await.map(|h| h.status())
    }))
}

/// Request cancellation through the session's task source.
pub fn cancel_task_on(tasks: &dyn Tasks, task_id: &str) -> bool {
    block_on(tasks.cancel_task(&TaskId(task_id.to_string())))
}
