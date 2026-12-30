//! The `Tasks` port: the trait a caller of the task registry holds, the task body trait its
//! bodies implement, and the port's own vocabulary.

use std::sync::Arc;

use async_trait::async_trait;
use tokio::sync::broadcast;

use tddy_task_handle::{TaskHandle, TaskId, TaskSpec, TaskStatus};

/// Trait implemented by task authors.
///
/// The body owns its child processes and is responsible for handling its own cancellation:
/// - Await `ctx.cancel_token().cancelled()` in each `tokio::select!` wait.
/// - On cancel: send `SIGINT` to each registered child PID, await exit, return `Cancelled`.
///
/// The registry provides a safety-net escalation (SIGTERM → SIGKILL) if the body does not
/// terminate within ~5 seconds of the cancel signal.
#[async_trait]
pub trait TaskBody: Send + 'static {
    /// Execute the task. Must return a terminal `TaskStatus`.
    async fn run(self: Box<Self>, ctx: tddy_task_handle::TaskContext) -> TaskStatus;
}

/// A task's lifecycle state, without its payload — what [`TaskFilter::states`] matches on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskState {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl TaskState {
    /// The lifecycle state of a status.
    pub fn of_status(status: &TaskStatus) -> Self {
        match status {
            TaskStatus::Pending => TaskState::Pending,
            TaskStatus::Running => TaskState::Running,
            TaskStatus::Completed { .. } => TaskState::Completed,
            TaskStatus::Failed { .. } => TaskState::Failed,
            TaskStatus::Cancelled => TaskState::Cancelled,
        }
    }
}

/// Which tasks [`Tasks::list_matching`] answers; an empty or `None` field matches every task.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TaskFilter {
    pub kind_prefix: Option<String>,
    /// The task's `host` label.
    pub host: Option<String>,
    pub session_id: Option<String>,
    pub states: Vec<TaskState>,
}

/// Event broadcast on task lifecycle changes in the registry.
#[derive(Clone)]
pub enum TaskRegistryEvent {
    Added(Arc<TaskHandle>),
    Updated(Arc<TaskHandle>),
    Removed(TaskId),
}

impl std::fmt::Debug for TaskRegistryEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TaskRegistryEvent::Added(h) => write!(f, "Added({:?})", h.id),
            TaskRegistryEvent::Updated(h) => write!(f, "Updated({:?})", h.id),
            TaskRegistryEvent::Removed(id) => write!(f, "Removed({:?})", id),
        }
    }
}

/// The port over a task registry: spawn, list, look up and cancel background tasks.
///
/// A caller holds an `Arc<dyn Tasks>` where it would have held the registry itself; the wiring
/// crates build the registry and pass it in. The methods are the registry's own, minus what only
/// its owner needs — the store, the retention policy and the exit escalation stay behind it.
#[async_trait]
pub trait Tasks: Send + Sync {
    /// Spawn `body` with `spec` — its labels, retention, channels and whether it gets a line
    /// log — and register it.
    async fn spawn_with(&self, body: Box<dyn TaskBody>, spec: TaskSpec) -> Arc<TaskHandle>;

    /// Look up a task by ID.
    async fn get(&self, id: &TaskId) -> Option<Arc<TaskHandle>>;

    /// Look up a task by its string ID.
    async fn get_by_str(&self, id: &str) -> Option<Arc<TaskHandle>>;

    /// Return a snapshot of all currently registered tasks.
    async fn list(&self) -> Vec<Arc<TaskHandle>>;

    /// The registered tasks `filter` matches, oldest first.
    async fn list_matching(&self, filter: &TaskFilter) -> Vec<Arc<TaskHandle>>;

    /// Request cooperative cancellation of a task. Returns whether a task was registered under
    /// `id`; the body handles its own cleanup, and a registry that owns its children escalates
    /// when it does not terminate in time.
    async fn cancel_task(&self, id: &TaskId) -> bool;

    /// Remove a task and, for a kept task, its stored record and log, so a restart does not
    /// restore it.
    async fn forget(&self, id: &TaskId) -> Result<(), tddy_task_handle::task_log::TaskLogError>;

    /// Subscribe to task list events (added / updated / removed).
    fn subscribe_list(&self) -> broadcast::Receiver<TaskRegistryEvent>;

    /// Subscribe to task list events and atomically capture the current snapshot.
    ///
    /// Subscribes BEFORE reading the snapshot so no events are lost for tasks spawned
    /// concurrently.
    async fn list_and_subscribe(
        &self,
    ) -> (Vec<Arc<TaskHandle>>, broadcast::Receiver<TaskRegistryEvent>);

    /// Register a task handle that was created externally.
    async fn register(&self, handle: Arc<TaskHandle>);

    /// Create and register a terminal task for an already-completed synchronous operation, and
    /// return its `TaskId`. Records every tool invocation in the registry without spawning a
    /// separate task for it.
    async fn create_terminal_task(
        &self,
        kind: String,
        session_id: String,
        result_json: Option<String>,
        terminal: TaskStatus,
    ) -> TaskId;
}

/// A source of fresh task registries, for a run that starts its own: the wiring crates pass the
/// factory, and the run calls [`TasksFactory::new_tasks`] where it would have built the registry.
pub trait TasksFactory: Send + Sync {
    /// A task registry, empty and independent of every other.
    fn new_tasks(&self) -> Arc<dyn Tasks>;
}
