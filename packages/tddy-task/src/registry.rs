//! Task registry: stores, spawns, and manages the lifecycle of background tasks.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::{broadcast, watch, RwLock};

use tddy_task_contract::{TaskBody, TaskFilter, TaskRegistryEvent, TaskState, Tasks, TasksFactory};
use tddy_task_handle::{
    ChannelKind, Retention, TaskChannel, TaskContext, TaskHandle, TaskId, TaskLog, TaskLogError,
    TaskSpec, TaskStatus, DEFAULT_LOG_CAP_BYTES,
};

use crate::registry_monitor::escalation_safety_net;
use crate::registry_monitor::exit_monitor;
use crate::task_store::{kept_task_record, TaskStore};

/// Maximum number of terminal tasks retained before evicting oldest-first.
const TERMINAL_TASK_CAP: usize = 200;
/// TTL for terminal tasks before they are automatically evicted.
pub(crate) const TERMINAL_TASK_TTL: Duration = Duration::from_secs(5 * 60);

/// The channel id of a task's line log.
pub(crate) const LOG_CHANNEL_ID: &str = "log";

/// Thread-safe registry of background tasks.
///
/// Unlike `ShellJobRegistry`, the `TaskRegistry` supports:
/// - `list()` — enumerate all tasks.
/// - Per-task PID tracking for cancellation.
/// - `CancellationToken`-based cooperative cancellation.
/// - Retention/cap policy for terminal tasks.
#[derive(Clone)]
pub struct TaskRegistry {
    tasks: Arc<RwLock<HashMap<TaskId, Arc<TaskHandle>>>>,
    task_events: Arc<broadcast::Sender<TaskRegistryEvent>>,
    pub(crate) store: Option<Arc<TaskStore>>,
}

impl Default for TaskRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl TaskRegistry {
    /// Create an empty registry.
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(256);
        Self {
            tasks: Arc::new(RwLock::new(HashMap::new())),
            task_events: Arc::new(tx),
            store: None,
        }
    }

    /// Write kept tasks to `store` and restore them from it (`restore_kept`).
    pub fn with_store(mut self, store: Arc<TaskStore>) -> Self {
        self.store = Some(store);
        self
    }

    /// Spawn `body` with labels, retention and an optional line log, and register it.
    ///
    /// A kept task's record is written to the store right away — one still running at a restart
    /// must be restorable — and rewritten just before its terminal status is published.
    pub async fn spawn_with<B: TaskBody>(&self, body: B, spec: TaskSpec) -> Arc<TaskHandle> {
        self.spawn_boxed(Box::new(body), spec).await
    }

    /// [`Self::spawn_with`] over an already-boxed body — the `Tasks` port's form, and the one
    /// its callers reach it through.
    pub async fn spawn_boxed(&self, body: Box<dyn TaskBody>, spec: TaskSpec) -> Arc<TaskHandle> {
        let id = TaskId::new();
        let log = match self.build_log(&id, &spec) {
            Ok(log) => log,
            Err(error) => {
                // A kept task that cannot persist its log cannot keep what it promises: it
                // registers and ends Failed straight away, the error in its status, and its
                // body never runs. `register_terminal` also starts the exit monitor, so the
                // failed task is still retired by its retention policy.
                let (handle, status_rx) = TaskHandle::with_spec(
                    id,
                    spec.session_id.clone(),
                    spec.kind.clone(),
                    vec![],
                    spec.labels.clone(),
                    spec.retention,
                    None,
                );
                handle.set_running();
                handle.set_terminal(TaskStatus::Failed {
                    message: error.to_string(),
                });
                self.register_terminal(Arc::clone(&handle), status_rx).await;
                return handle;
            }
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
        if spec.retention == Retention::Kept {
            if let Some(store) = &self.store {
                let record = kept_task_record(&handle, &handle.status());
                if let Err(error) = store.save_task(&record) {
                    log::error!(
                        target: "tddy_task::registry",
                        "task {} not persisted: {error}",
                        handle.id
                    );
                }
            }
        }
        self.register_and_launch(handle, status_rx, body).await
    }

    /// The task's line log, when `spec` asks for one: mirrored to the store for a kept task,
    /// in memory otherwise. A kept task whose log cannot be persisted is an error — the caller
    /// fails the task rather than silently dropping its persistence.
    fn build_log(
        &self,
        id: &TaskId,
        spec: &TaskSpec,
    ) -> Result<Option<Arc<TaskLog>>, TaskLogError> {
        if !spec.with_log {
            return Ok(None);
        }
        if spec.retention == Retention::Kept {
            if let Some(store) = &self.store {
                // A brand-new task id never has a stored log yet; a failure here means the
                // store's file system is broken or its log file is unreadable.
                return Ok(Some(Arc::new(TaskLog::persisted(
                    store.fs(),
                    store.log_path(id),
                    DEFAULT_LOG_CAP_BYTES,
                )?)));
            }
        }
        Ok(Some(Arc::new(TaskLog::in_memory(DEFAULT_LOG_CAP_BYTES))))
    }

    /// The registered tasks `filter` matches, oldest first.
    pub async fn list_matching(&self, filter: &TaskFilter) -> Vec<Arc<TaskHandle>> {
        let mut matched: Vec<Arc<TaskHandle>> = self
            .tasks
            .read()
            .await
            .values()
            .filter(|handle| filter_matches(filter, handle))
            .cloned()
            .collect();
        matched.sort_by(|a, b| {
            a.created_unix_ms
                .cmp(&b.created_unix_ms)
                .then_with(|| a.id.0.cmp(&b.id.0))
        });
        matched
    }

    /// Register a task handle that was created externally.
    pub async fn register(&self, handle: Arc<TaskHandle>) {
        self.tasks
            .write()
            .await
            .insert(handle.id.clone(), Arc::clone(&handle));
        let _ = self.task_events.send(TaskRegistryEvent::Added(handle));
    }

    /// Look up a task by ID.
    pub async fn get(&self, id: &TaskId) -> Option<Arc<TaskHandle>> {
        self.tasks.read().await.get(id).cloned()
    }

    /// Look up a task by its string ID.
    pub async fn get_by_str(&self, id: &str) -> Option<Arc<TaskHandle>> {
        self.get(&TaskId(id.to_string())).await
    }

    /// Remove a task from the registry.
    pub async fn remove(&self, id: &TaskId) {
        self.tasks.write().await.remove(id);
        let _ = self
            .task_events
            .send(TaskRegistryEvent::Removed(id.clone()));
    }

    /// Remove a task from the registry and, for a kept task, its stored record and log, so a
    /// restart does not restore it (`#start-tab` 3/8: a dismissed session start).
    pub async fn forget(
        &self,
        id: &TaskId,
    ) -> Result<(), tddy_task_handle::task_log::TaskLogError> {
        self.remove(id).await;
        match &self.store {
            Some(store) => store.drop_task(id),
            None => Ok(()),
        }
    }

    /// Return a snapshot of all currently registered tasks.
    pub async fn list(&self) -> Vec<Arc<TaskHandle>> {
        self.tasks.read().await.values().cloned().collect()
    }

    /// Spawn a task body and register the resulting `TaskHandle`.
    ///
    /// The handle is inserted **before** the body starts (so a racing `WatchTask` never
    /// misses the registration — mirroring the `CliSessionManager` pattern at
    /// `claude_cli_session.rs:223`).
    ///
    /// Returns the `Arc<TaskHandle>` so callers can embed the `task_id` in their response.
    pub async fn spawn<B: TaskBody>(
        &self,
        body: B,
        kind: impl Into<String>,
        session_id: impl Into<String>,
        channels: Vec<Arc<TaskChannel>>,
    ) -> Arc<TaskHandle> {
        let id = TaskId::new();
        let (handle, status_rx) = TaskHandle::new(id, session_id.into(), kind.into(), channels);
        self.register_and_launch(handle, status_rx, Box::new(body))
            .await
    }

    /// Insert `handle`, run `body`, and monitor the exit for retention. The handle is inserted
    /// **before** the body starts, so a racing `WatchTask` never misses the registration.
    async fn register_and_launch(
        &self,
        handle: Arc<TaskHandle>,
        status_rx: watch::Receiver<TaskStatus>,
        body: Box<dyn TaskBody>,
    ) -> Arc<TaskHandle> {
        self.tasks
            .write()
            .await
            .insert(handle.id.clone(), Arc::clone(&handle));
        let _ = self
            .task_events
            .send(TaskRegistryEvent::Added(Arc::clone(&handle)));

        let handle_for_body = Arc::clone(&handle);
        let handle_for_monitor = Arc::clone(&handle);
        let registry_for_monitor = self.clone();
        let event_tx = Arc::clone(&self.task_events);
        let store = self.store.clone();

        // The task is launched — it is Running from here on, deterministically, so a caller that
        // immediately lists tasks sees it as one.
        handle.set_running();

        tokio::spawn(async move {
            let ctx = TaskContext::new(Arc::clone(&handle_for_body));
            let terminal = body.run(ctx).await;
            // The record is written before the terminal status is published, so a reader that
            // observes the task terminal can restore it from the store.
            if handle_for_body.retention() == Retention::Kept {
                if let Some(store) = &store {
                    let record = kept_task_record(&handle_for_body, &terminal);
                    if let Err(error) = store.save_task(&record) {
                        log::error!(
                            target: "tddy_task::registry",
                            "task {} not persisted: {error}",
                            handle_for_body.id
                        );
                    }
                }
            }
            handle_for_body.set_terminal(terminal);
        });

        tokio::spawn(exit_monitor(
            handle_for_monitor,
            status_rx,
            registry_for_monitor,
            event_tx,
        ));

        handle
    }

    /// Register a task that has already reached a terminal state (e.g., a synchronous tool call
    /// run inline and wrapped as a task for observability).
    ///
    /// Like `spawn`, inserts the handle and launches an `exit_monitor` so the retention/cap
    /// policy (5-min TTL + 200-task cap) still applies.
    pub(crate) async fn register_terminal(
        &self,
        handle: Arc<TaskHandle>,
        status_rx: watch::Receiver<TaskStatus>,
    ) {
        self.tasks
            .write()
            .await
            .insert(handle.id.clone(), Arc::clone(&handle));
        let _ = self
            .task_events
            .send(TaskRegistryEvent::Added(Arc::clone(&handle)));
        tokio::spawn(exit_monitor(
            handle,
            status_rx,
            self.clone(),
            Arc::clone(&self.task_events),
        ));
    }

    /// Create and register a terminal task for an already-completed synchronous operation.
    ///
    /// Returns the new `TaskId`. Callers (e.g. `execute_tool`) use this to record every tool
    /// invocation in the registry without spawning a separate tokio task.
    pub async fn create_terminal_task(
        &self,
        kind: impl Into<String>,
        session_id: impl Into<String>,
        result_json: Option<String>,
        terminal: TaskStatus,
    ) -> TaskId {
        let task_id = TaskId::new();
        let (handle, status_rx) =
            TaskHandle::new(task_id.clone(), session_id.into(), kind.into(), vec![]);
        handle.set_running();
        if let Some(json) = result_json {
            *handle.result_json.lock().unwrap() = Some(json);
        }
        handle.set_terminal(terminal);
        self.register_terminal(handle, status_rx).await;
        task_id
    }

    /// Request cooperative cancellation of a task.
    ///
    /// Signals the task's `CancellationToken`. If the body does not terminate within the
    /// grace period, the safety-net escalation sends SIGTERM then SIGKILL to all registered
    /// child PIDs.
    pub async fn cancel_task(&self, id: &TaskId) -> bool {
        let handle = match self.get(id).await {
            Some(h) => h,
            None => return false,
        };
        handle.cancel.cancel();
        // Spawn the escalation safety net.
        let handle_clone = Arc::clone(&handle);
        tokio::spawn(async move {
            escalation_safety_net(handle_clone).await;
        });
        true
    }

    /// Evict the oldest terminal tasks beyond the cap. Kept tasks live outside the cap.
    pub(crate) async fn evict_over_cap(&self) {
        let evicted = {
            let mut tasks = self.tasks.write().await;
            // Collect terminal task IDs with their creation timestamps.
            let mut terminal: Vec<(u64, TaskId)> = tasks
                .values()
                .filter(|h| h.status().is_terminal() && h.retention() != Retention::Kept)
                .map(|h| (h.created_unix_ms, h.id.clone()))
                .collect();
            if terminal.len() <= TERMINAL_TASK_CAP {
                return;
            }
            // Sort oldest-first and remove the excess.
            terminal.sort_by_key(|(ts, _)| *ts);
            let excess = terminal.len() - TERMINAL_TASK_CAP;
            let to_evict: Vec<TaskId> = terminal
                .into_iter()
                .take(excess)
                .map(|(_, id)| id)
                .collect();
            for id in &to_evict {
                tasks.remove(id);
            }
            to_evict
        };
        for id in evicted {
            let _ = self.task_events.send(TaskRegistryEvent::Removed(id));
        }
    }

    /// Subscribe to task list events (added / updated / removed).
    pub fn subscribe_list(&self) -> broadcast::Receiver<TaskRegistryEvent> {
        self.task_events.subscribe()
    }

    /// Subscribe to task list events and atomically capture the current snapshot.
    ///
    /// Subscribes BEFORE reading the snapshot so no events are lost for tasks
    /// spawned concurrently.
    pub async fn list_and_subscribe(
        &self,
    ) -> (Vec<Arc<TaskHandle>>, broadcast::Receiver<TaskRegistryEvent>) {
        let rx = self.task_events.subscribe();
        let snapshot = self.list().await;
        (snapshot, rx)
    }
}

/// The registry behind the `Tasks` port: the wiring crates build a registry and hand it to the
/// crates that hold the port, so a caller spawns, lists and cancels tasks without naming the
/// registry.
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

/// Which tasks `filter` accepts.
fn filter_matches(filter: &TaskFilter, handle: &TaskHandle) -> bool {
    if let Some(kind_prefix) = &filter.kind_prefix {
        if !handle.kind.starts_with(kind_prefix) {
            return false;
        }
    }
    if let Some(host) = &filter.host {
        if handle.labels().get(tddy_task_handle::LABEL_HOST) != Some(host.as_str()) {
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
    use async_trait::async_trait;

    // ── Test bodies ──────────────────────────────────────────────────────────

    struct CompletingBody;

    #[async_trait]
    impl TaskBody for CompletingBody {
        async fn run(self: Box<Self>, _ctx: TaskContext) -> TaskStatus {
            TaskStatus::Completed { exit_code: Some(0) }
        }
    }

    struct WaitForCancelBody;

    #[async_trait]
    impl TaskBody for WaitForCancelBody {
        async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
            ctx.cancel_token().cancelled().await;
            TaskStatus::Cancelled
        }
    }

    // ── Helpers ──────────────────────────────────────────────────────────────

    /// Block until the handle reaches any terminal status.
    async fn wait_terminal(handle: &TaskHandle) {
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

    /// Spawn `n` instant-completing tasks and drain each to terminal before returning.
    /// Used to exercise the cap eviction path without a loop in the test body.
    async fn spawn_and_drain(registry: &TaskRegistry, n: usize) {
        for _ in 0..n {
            let handle = registry.spawn(CompletingBody, "test", "s", vec![]).await;
            wait_terminal(&handle).await;
            registry.evict_over_cap().await;
        }
    }

    // ── Tests ────────────────────────────────────────────────────────────────

    #[tokio::test]
    async fn registered_task_appears_in_list() {
        // Given
        let registry = TaskRegistry::new();
        let id = TaskId::new();
        let (handle, _rx) = TaskHandle::new(
            id.clone(),
            "test-session".to_string(),
            "test".to_string(),
            vec![],
        );

        // When
        registry.register(Arc::clone(&handle)).await;
        let listed = registry.list().await;

        // Then
        assert_eq!(listed.len(), 1, "list must show the registered task");
        assert_eq!(listed[0].id, id);
    }

    #[tokio::test]
    async fn spawned_body_reaches_completed_status() {
        // Given
        let registry = TaskRegistry::new();

        // When
        let handle = registry
            .spawn(CompletingBody, "test", "session", vec![])
            .await;

        // Then
        wait_terminal(&handle).await;
        assert!(
            matches!(
                handle.status(),
                TaskStatus::Completed { exit_code: Some(0) }
            ),
            "must complete with exit_code 0"
        );
    }

    #[tokio::test]
    async fn late_subscriber_receives_buffered_bytes_then_new_bytes_live() {
        // Given — a channel that already has buffered output before subscription
        let ch = TaskChannel::output_only("0", "combined", ChannelKind::Combined);
        ch.write(bytes::Bytes::from("hello"));

        // When — subscribe after the write, then write more
        let replay = ch.replay_capture();
        let mut rx = ch.subscribe();
        ch.write(bytes::Bytes::from(" world"));

        // Then — replay buffer contains the pre-subscription bytes
        assert_eq!(
            &replay, b"hello",
            "replay must contain pre-subscription bytes"
        );
        // And the live stream delivers the post-subscription byte
        let live = rx.recv().await.expect("live recv must succeed");
        assert_eq!(
            &live[..],
            b" world",
            "live stream must deliver post-subscription bytes"
        );
    }

    #[tokio::test]
    async fn cancel_signal_reaches_body_and_task_reports_cancelled() {
        // Given
        let registry = TaskRegistry::new();
        let handle = registry
            .spawn(WaitForCancelBody, "test", "session", vec![])
            .await;

        // When
        registry.cancel_task(&handle.id).await;

        // Then
        wait_terminal(&handle).await;
        assert_eq!(
            handle.status(),
            TaskStatus::Cancelled,
            "body must report Cancelled after cancel signal"
        );
    }

    #[tokio::test]
    async fn registry_evicts_oldest_tasks_when_cap_is_exceeded() {
        // Given — spawn more than TERMINAL_TASK_CAP instant tasks
        let registry = TaskRegistry::new();

        // When — fill beyond the cap, draining each task before the next spawn
        spawn_and_drain(&registry, TERMINAL_TASK_CAP + 10).await;

        // Then
        let count = registry.list().await.len();
        assert!(
            count <= TERMINAL_TASK_CAP,
            "registry must not exceed cap of {TERMINAL_TASK_CAP}; got {count}"
        );
    }

    // ── TaskRegistryEvent broadcast tests ────────────────────────────────────

    #[tokio::test]
    async fn subscribe_list_receives_added_event_on_spawn() {
        // Given
        let registry = TaskRegistry::new();
        let mut rx = registry.subscribe_list();

        // When
        let handle = registry
            .spawn(CompletingBody, "shell", "session", vec![])
            .await;

        // Then — first event must be Added with matching task_id
        let event = rx
            .recv()
            .await
            .expect("must receive Added event after spawn");
        match event {
            TaskRegistryEvent::Added(h) => {
                assert_eq!(
                    h.id, handle.id,
                    "Added event must carry the spawned task's id"
                );
            }
            other => panic!("expected Added, got {:?}", other),
        }
    }

    #[tokio::test]
    async fn subscribe_list_receives_updated_event_on_running_transition() {
        // Given — a task that stays running until cancelled so we can observe Running transition
        let registry = TaskRegistry::new();
        let mut rx = registry.subscribe_list();

        let handle = registry
            .spawn(WaitForCancelBody, "test", "session", vec![])
            .await;

        // Drain Added event
        loop {
            let event = rx.recv().await.expect("must receive event");
            if matches!(&event, TaskRegistryEvent::Added(h) if h.id == handle.id) {
                break;
            }
        }

        // Then — an Updated event arrives with Running status
        let event = rx
            .recv()
            .await
            .expect("must receive Updated event for Running");
        match event {
            TaskRegistryEvent::Updated(h) => {
                assert_eq!(h.id, handle.id);
                assert_eq!(
                    h.status(),
                    TaskStatus::Running,
                    "Updated event after spawn must carry Running status"
                );
            }
            other => panic!("expected Updated(Running), got {:?}", other),
        }

        // Cleanup
        registry.cancel_task(&handle.id).await;
        wait_terminal(&handle).await;
    }

    #[tokio::test]
    async fn subscribe_list_receives_removed_event_on_eviction() {
        // Given — spawn a completing task and wait for it to finish, then force eviction
        let registry = TaskRegistry::new();
        let mut rx = registry.subscribe_list();

        let handle = registry
            .spawn(CompletingBody, "test", "session", vec![])
            .await;
        wait_terminal(&handle).await;

        // Force immediate removal (simulates TTL expiry or cap eviction)
        registry.remove(&handle.id).await;

        // Then — a Removed event arrives with the task_id
        loop {
            let event = rx.recv().await.expect("must receive event");
            if let TaskRegistryEvent::Removed(id) = event {
                assert_eq!(
                    id, handle.id,
                    "Removed event must carry the evicted task's id"
                );
                return;
            }
        }
    }

    #[tokio::test]
    async fn list_and_subscribe_returns_snapshot_then_live_events() {
        // Given — a task already in the registry before subscribe
        let registry = TaskRegistry::new();
        let existing = registry
            .spawn(WaitForCancelBody, "existing", "session", vec![])
            .await;
        // Wait for Running so status is stable
        let mut status_rx = existing.status_watch();
        loop {
            if matches!(*status_rx.borrow(), TaskStatus::Running) {
                break;
            }
            status_rx.changed().await.unwrap();
        }

        // When — call list_and_subscribe
        let (snapshot, mut rx) = registry.list_and_subscribe().await;

        // Then — snapshot contains the existing task
        assert!(
            snapshot.iter().any(|h| h.id == existing.id),
            "snapshot must include task that existed before subscribe"
        );

        // And — a new spawn fires an Added live event
        let new_handle = registry
            .spawn(CompletingBody, "new", "session", vec![])
            .await;

        let event = rx
            .recv()
            .await
            .expect("must receive Added event for new task");
        match event {
            TaskRegistryEvent::Added(h) => {
                assert_eq!(
                    h.id, new_handle.id,
                    "live Added event must carry new task id"
                );
            }
            other => panic!("expected Added, got {:?}", other),
        }

        // Cleanup
        registry.cancel_task(&existing.id).await;
        wait_terminal(&existing).await;
    }

    #[tokio::test]
    async fn list_and_subscribe_no_events_lost_when_spawn_races_subscribe() {
        // Verify that list_and_subscribe() subscribes BEFORE reading the snapshot,
        // so a task spawned concurrently appears in either the snapshot or the event stream.
        let registry = TaskRegistry::new();

        // Spawn a task concurrently with list_and_subscribe
        let registry_clone = registry.clone();
        let spawn_handle = tokio::spawn(async move {
            registry_clone
                .spawn(CompletingBody, "racing", "session", vec![])
                .await
        });

        let (snapshot, mut rx) = registry.list_and_subscribe().await;
        let raced_handle = spawn_handle.await.unwrap();

        // The raced task must appear in snapshot OR in the first few live events
        let in_snapshot = snapshot.iter().any(|h| h.id == raced_handle.id);
        if !in_snapshot {
            // Must appear as a live event — drain up to 10 events looking for it
            let mut found = false;
            for _ in 0..10 {
                match rx.try_recv() {
                    Ok(TaskRegistryEvent::Added(h)) if h.id == raced_handle.id => {
                        found = true;
                        break;
                    }
                    Ok(_) => continue,
                    Err(_) => break,
                }
            }
            assert!(
                found,
                "racing task must appear in snapshot or live events — no events lost"
            );
        }
    }
}
