//! The registry behind the `Tasks` port: the wiring crates build a registry and hand it to the
//! crates that hold the port, so a caller spawns, lists and cancels tasks without naming the
//! registry.

use std::sync::Arc;

use async_trait::async_trait;

use tokio::sync::broadcast;

use tddy_task_contract::{TaskBody, TaskFilter, TaskRegistryEvent, Tasks, TasksFactory};
use tddy_task_handle::{TaskHandle, TaskId, TaskSpec, TaskStatus};

use crate::registry::TaskRegistry;

#[async_trait]
impl Tasks for TaskRegistry {
    async fn spawn_with(&self, body: Box<dyn TaskBody>, spec: TaskSpec) -> Arc<TaskHandle> {
        self.spawn_boxed(body, spec).await
    }

    async fn get(&self, id: &TaskId) -> Option<Arc<TaskHandle>> {
        TaskRegistry::get(self, id).await
    }

    async fn get_by_str(&self, id: &str) -> Option<Arc<TaskHandle>> {
        TaskRegistry::get_by_str(self, id).await
    }

    async fn list(&self) -> Vec<Arc<TaskHandle>> {
        TaskRegistry::list(self).await
    }

    async fn list_matching(&self, filter: &TaskFilter) -> Vec<Arc<TaskHandle>> {
        TaskRegistry::list_matching(self, filter).await
    }

    async fn cancel_task(&self, id: &TaskId) -> bool {
        TaskRegistry::cancel_task(self, id).await
    }

    async fn forget(&self, id: &TaskId) -> Result<(), tddy_task_handle::task_log::TaskLogError> {
        TaskRegistry::forget(self, id).await
    }

    fn subscribe_list(&self) -> broadcast::Receiver<TaskRegistryEvent> {
        TaskRegistry::subscribe_list(self)
    }

    async fn list_and_subscribe(
        &self,
    ) -> (Vec<Arc<TaskHandle>>, broadcast::Receiver<TaskRegistryEvent>) {
        TaskRegistry::list_and_subscribe(self).await
    }

    async fn register(&self, handle: Arc<TaskHandle>) {
        TaskRegistry::register(self, handle).await
    }

    async fn create_terminal_task(
        &self,
        kind: String,
        session_id: String,
        result_json: Option<String>,
        terminal: TaskStatus,
    ) -> TaskId {
        TaskRegistry::create_terminal_task(self, kind, session_id, result_json, terminal).await
    }
}

/// A source of fresh registries, for a run that starts its own: the wiring crates pass the
/// factory, and the run calls [`TasksFactory::new_tasks`] where it would have built the registry.
pub struct TaskRegistryFactory;

impl TasksFactory for TaskRegistryFactory {
    fn new_tasks(&self) -> Arc<dyn Tasks> {
        Arc::new(TaskRegistry::new())
    }
}
