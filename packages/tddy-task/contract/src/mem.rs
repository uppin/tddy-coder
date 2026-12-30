//! The in-memory fake of the [`Tasks`] port: what the tests of its callers run against.
//!
//! It keeps the same observable behaviour a test relies on — a spawned body runs and reaches
//! its terminal status, a cancelled body sees its cancellation token fire, a registered handle
//! is listed and looked up, the events are broadcast — and none of what only the real registry
//! owns: the store, the retention policy, the terminal-task cap and the exit escalation.
//!
//! The events are the registry's: `Added` for every task the fake takes in, and for a task it
//! keeps itself (spawned, or recorded as already ended) `Updated` on each status change and
//! once more when the task has ended. A registered handle gets `Added` only. `Removed` is sent
//! only for a task a caller forgets, because the fake never evicts one itself.

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use tokio::sync::{broadcast, watch, RwLock};

use tddy_task_handle::{
    ChannelKind, TaskChannel, TaskHandle, TaskId, TaskLog, TaskSpec, TaskStatus,
    DEFAULT_LOG_CAP_BYTES, LABEL_HOST,
};

use crate::port::{TaskBody, TaskFilter, TaskRegistryEvent, TaskState, Tasks, TasksFactory};

/// The channel id of a task's line log, as the real registry names it.
const LOG_CHANNEL_ID: &str = "log";

/// A task registry in memory: the fake behind the [`Tasks`] port.
#[derive(Clone)]
pub struct MemTasks {
    tasks: Arc<RwLock<HashMap<TaskId, Arc<TaskHandle>>>>,
    events: Arc<broadcast::Sender<TaskRegistryEvent>>,
}

impl Default for MemTasks {
    fn default() -> Self {
        Self::new()
    }
}

impl MemTasks {
    /// An empty fake.
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(256);
        Self {
            tasks: Arc::new(RwLock::new(HashMap::new())),
            events: Arc::new(tx),
        }
    }

    /// Insert `handle` and broadcast its `Added` event.
    async fn add(&self, handle: Arc<TaskHandle>) {
        self.tasks
            .write()
            .await
            .insert(handle.id.clone(), Arc::clone(&handle));
        let _ = self
            .events
            .send(TaskRegistryEvent::Added(Arc::clone(&handle)));
    }

    /// Broadcast `Updated` on each status change of `handle`, and once more when it has ended —
    /// the events of the registry's exit monitor, without its retention.
    fn monitor(&self, handle: Arc<TaskHandle>, mut status_rx: watch::Receiver<TaskStatus>) {
        let events = Arc::clone(&self.events);
        tokio::spawn(async move {
            loop {
                if status_rx.borrow().is_terminal() {
                    break;
                }
                if status_rx.changed().await.is_err() {
                    break;
                }
                let _ = events.send(TaskRegistryEvent::Updated(Arc::clone(&handle)));
            }
            let _ = events.send(TaskRegistryEvent::Updated(handle));
        });
    }
}

impl TasksFactory for MemTasks {
    fn new_tasks(&self) -> Arc<dyn Tasks> {
        Arc::new(Self::new())
    }
}

#[async_trait]
impl Tasks for MemTasks {
    async fn spawn_with(&self, body: Box<dyn TaskBody>, spec: TaskSpec) -> Arc<TaskHandle> {
        let id = TaskId::new();
        let log = if spec.with_log {
            Some(Arc::new(TaskLog::in_memory(DEFAULT_LOG_CAP_BYTES)))
        } else {
            None
        };
        let mut channels = spec.channels.clone();
        if log.is_some() {
            channels.push(TaskChannel::output_only(
                LOG_CHANNEL_ID,
                "line log",
                ChannelKind::Log,
            ));
        }
        let (handle, status_rx) = TaskHandle::with_spec(
            id,
            spec.session_id.clone(),
            spec.kind.clone(),
            channels,
            spec.labels.clone(),
            spec.retention,
            log,
        );
        self.add(Arc::clone(&handle)).await;

        // The handle is in the list before the body starts, so a caller that immediately lists
        // tasks sees it as one — the registry's own order.
        handle.set_running();

        let handle_for_body = Arc::clone(&handle);
        tokio::spawn(async move {
            let ctx = tddy_task_handle::TaskContext::new(Arc::clone(&handle_for_body));
            let terminal = body.run(ctx).await;
            handle_for_body.set_terminal(terminal);
        });
        self.monitor(Arc::clone(&handle), status_rx);
        handle
    }

    async fn get(&self, id: &TaskId) -> Option<Arc<TaskHandle>> {
        self.tasks.read().await.get(id).cloned()
    }

    async fn get_by_str(&self, id: &str) -> Option<Arc<TaskHandle>> {
        self.get(&TaskId(id.to_string())).await
    }

    async fn list(&self) -> Vec<Arc<TaskHandle>> {
        self.tasks.read().await.values().cloned().collect()
    }

    async fn list_matching(&self, filter: &TaskFilter) -> Vec<Arc<TaskHandle>> {
        let mut matched: Vec<Arc<TaskHandle>> = self
            .tasks
            .read()
            .await
            .values()
            .filter(|handle| matches_filter(filter, handle))
            .cloned()
            .collect();
        matched.sort_by(|a, b| {
            a.created_unix_ms
                .cmp(&b.created_unix_ms)
                .then_with(|| a.id.0.cmp(&b.id.0))
        });
        matched
    }

    async fn cancel_task(&self, id: &TaskId) -> bool {
        match self.get(id).await {
            Some(handle) => {
                handle.cancel.cancel();
                true
            }
            None => false,
        }
    }

    async fn forget(&self, id: &TaskId) -> Result<(), tddy_task_handle::task_log::TaskLogError> {
        self.tasks.write().await.remove(id);
        let _ = self.events.send(TaskRegistryEvent::Removed(id.clone()));
        Ok(())
    }

    fn subscribe_list(&self) -> broadcast::Receiver<TaskRegistryEvent> {
        self.events.subscribe()
    }

    async fn list_and_subscribe(
        &self,
    ) -> (Vec<Arc<TaskHandle>>, broadcast::Receiver<TaskRegistryEvent>) {
        let rx = self.events.subscribe();
        let snapshot = self.list().await;
        (snapshot, rx)
    }

    async fn register(&self, handle: Arc<TaskHandle>) {
        self.add(handle).await;
    }

    async fn create_terminal_task(
        &self,
        kind: String,
        session_id: String,
        result_json: Option<String>,
        terminal: TaskStatus,
    ) -> TaskId {
        let task_id = TaskId::new();
        let (handle, status_rx) = TaskHandle::new(task_id.clone(), session_id, kind, vec![]);
        handle.set_running();
        if let Some(json) = result_json {
            *handle.result_json.lock().unwrap() = Some(json);
        }
        handle.set_terminal(terminal);
        self.add(Arc::clone(&handle)).await;
        self.monitor(handle, status_rx);
        task_id
    }
}

/// Which tasks `filter` accepts.
fn matches_filter(filter: &TaskFilter, handle: &TaskHandle) -> bool {
    if let Some(kind_prefix) = &filter.kind_prefix {
        if !handle.kind.starts_with(kind_prefix) {
            return false;
        }
    }
    if let Some(host) = &filter.host {
        if handle.labels().get(LABEL_HOST) != Some(host.as_str()) {
            return false;
        }
    }
    if let Some(session_id) = &filter.session_id {
        if handle.session_id != *session_id {
            return false;
        }
    }
    if !filter.states.is_empty() {
        let state = TaskState::of_status(&handle.status());
        if !filter.states.contains(&state) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use tddy_task_handle::TaskContext;

    /// Only stops a test whose event never comes from hanging; no assertion rests on it.
    const HANG_GUARD: Duration = Duration::from_secs(60);

    struct Completes;

    #[async_trait]
    impl TaskBody for Completes {
        async fn run(self: Box<Self>, _ctx: TaskContext) -> TaskStatus {
            TaskStatus::Completed { exit_code: Some(0) }
        }
    }

    struct RunsUntilCancelled;

    #[async_trait]
    impl TaskBody for RunsUntilCancelled {
        async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
            ctx.cancel_token().cancelled().await;
            TaskStatus::Cancelled
        }
    }

    fn a_spec() -> TaskSpec {
        TaskSpec {
            kind: "test".to_string(),
            session_id: "a-session".to_string(),
            ..TaskSpec::default()
        }
    }

    async fn next_event(rx: &mut broadcast::Receiver<TaskRegistryEvent>) -> TaskRegistryEvent {
        tokio::time::timeout(HANG_GUARD, rx.recv())
            .await
            .expect("no further task event arrived")
            .expect("the task event channel failed")
    }

    async fn assert_added(rx: &mut broadcast::Receiver<TaskRegistryEvent>, id: &TaskId) {
        match next_event(rx).await {
            TaskRegistryEvent::Added(handle) => assert_eq!(&handle.id, id),
            other => panic!("expected Added, got {other:?}"),
        }
    }

    /// The status of the first `Updated` of task `id` that shows it ended.
    async fn terminal_update(
        rx: &mut broadcast::Receiver<TaskRegistryEvent>,
        id: &TaskId,
    ) -> TaskStatus {
        loop {
            match next_event(rx).await {
                TaskRegistryEvent::Updated(handle) => {
                    assert_eq!(&handle.id, id);
                    if handle.status().is_terminal() {
                        return handle.status();
                    }
                }
                other => panic!("expected Updated, got {other:?}"),
            }
        }
    }

    #[tokio::test]
    async fn a_spawned_task_that_ends_is_announced_as_updated() {
        // Given
        let tasks = MemTasks::new();
        let mut events = tasks.subscribe_list();

        // When
        let handle = tasks.spawn_with(Box::new(Completes), a_spec()).await;

        // Then
        assert_added(&mut events, &handle.id).await;
        assert_eq!(
            terminal_update(&mut events, &handle.id).await,
            TaskStatus::Completed { exit_code: Some(0) }
        );
    }

    #[tokio::test]
    async fn a_cancelled_task_is_announced_as_updated_once_it_ends() {
        // Given
        let tasks = MemTasks::new();
        let mut events = tasks.subscribe_list();
        let handle = tasks
            .spawn_with(Box::new(RunsUntilCancelled), a_spec())
            .await;

        // When
        tasks.cancel_task(&handle.id).await;

        // Then
        assert_added(&mut events, &handle.id).await;
        assert_eq!(
            terminal_update(&mut events, &handle.id).await,
            TaskStatus::Cancelled
        );
    }

    #[tokio::test]
    async fn a_forgotten_task_is_announced_as_removed_and_no_longer_listed() {
        // Given
        let tasks = MemTasks::new();
        let handle = tasks
            .spawn_with(Box::new(RunsUntilCancelled), a_spec())
            .await;
        let mut events = tasks.subscribe_list();

        // When
        tasks.forget(&handle.id).await.expect("forget the task");

        // Then
        match next_event(&mut events).await {
            TaskRegistryEvent::Removed(id) => assert_eq!(id, handle.id),
            other => panic!("expected Removed, got {other:?}"),
        }
        assert!(tasks.list().await.is_empty());
    }

    #[tokio::test]
    async fn a_task_recorded_as_already_ended_is_announced_as_updated() {
        // Given
        let tasks = MemTasks::new();
        let mut events = tasks.subscribe_list();

        // When
        let id = tasks
            .create_terminal_task(
                "test".to_string(),
                "a-session".to_string(),
                None,
                TaskStatus::Cancelled,
            )
            .await;

        // Then
        assert_added(&mut events, &id).await;
        assert_eq!(
            terminal_update(&mut events, &id).await,
            TaskStatus::Cancelled
        );
    }
}
