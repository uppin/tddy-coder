//! A session's start in the session list (`#start-tab` 3/8): each start of the caller's that has
//! not become a listed session, read from its kept start task — the task's labels, its state, and
//! the last line of its log (n1's start log, `start_task_log`).
//!
//! A running start is listed; a succeeded one only until the session it created is listed beside
//! it ([`starts_still_becoming_sessions`]); a failed or cancelled one until it is dismissed
//! (`session_start_dismiss`).

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tddy_rpc::Status;
use tddy_service_interface::proto::session::{SessionEntry, SessionStartEntry, SessionStartState};
use tddy_task_api::api::{TaskHandle, TaskRegistryEvent, TaskStatus, Tasks};
use tokio::sync::broadcast::error::RecvError;

use crate::session_list_feed::SessionListFeed;
use crate::start_task_log::{
    START_END_TAG, START_LABEL_AGENT, START_LABEL_DISPLAY_NAME,
    START_LABEL_ORCHESTRATOR_SESSION_ID, START_LABEL_OS_USER, START_LABEL_PROJECT_ID,
    START_LABEL_SESSION_TYPE, START_LABEL_TARGET,
};

/// The `kind` a session start's task is registered under.
pub use crate::start_task::START_TASK_KIND;

/// This host's starts for the feed's user.
#[async_trait::async_trait]
pub trait StartLister: Send + Sync {
    async fn list_starts(&self) -> Result<Vec<SessionStartEntry>, Status>;
}

/// The starts in a task registry: its tasks of the start kind labelled with `os_user`, each as
/// [`start_entry_of`] reads it, oldest first.
pub struct RegistryStartLister {
    pub registry: Arc<dyn Tasks>,
    pub os_user: String,
    pub daemon_instance_id: String,
}

#[async_trait::async_trait]
impl StartLister for RegistryStartLister {
    async fn list_starts(&self) -> Result<Vec<SessionStartEntry>, Status> {
        let mut handles: Vec<Arc<TaskHandle>> = self
            .registry
            .list()
            .await
            .into_iter()
            .filter(|handle| {
                handle.kind == START_TASK_KIND
                    && handle.labels().get(START_LABEL_OS_USER) == Some(self.os_user.as_str())
            })
            .collect();
        handles.sort_by(|a, b| {
            a.created_unix_ms
                .cmp(&b.created_unix_ms)
                .then_with(|| a.id.0.cmp(&b.id.0))
        });
        Ok(handles
            .iter()
            .map(|handle| start_entry_of(handle, &self.daemon_instance_id))
            .collect())
    }
}

/// `handle`, a start task, as the session list shows it on `daemon_instance_id`: its labels
/// (`start_task_log::START_LABEL_*`), its state, the text of its log's last line, the error of a
/// failed start and the session a succeeded one created (from its `start.end` line), and when it
/// started and finished.
pub fn start_entry_of(handle: &TaskHandle, daemon_instance_id: &str) -> SessionStartEntry {
    let labels = handle.labels();
    let label = |key: &str| labels.get(key).unwrap_or_default().to_string();
    let last_line = handle
        .log()
        .and_then(|log| log.tail(1).lines.into_iter().next());
    let (state, error) = match handle.status() {
        TaskStatus::Pending | TaskStatus::Running => {
            (SessionStartState::SessionStartRunning, String::new())
        }
        TaskStatus::Completed { .. } => (SessionStartState::SessionStartSucceeded, String::new()),
        TaskStatus::Failed { message } => (SessionStartState::SessionStartFailed, message),
        TaskStatus::Cancelled => (SessionStartState::SessionStartCancelled, String::new()),
    };
    let session_id = session_id_of(handle, last_line.as_ref());
    SessionStartEntry {
        task_id: handle.id.0.clone(),
        daemon_instance_id: daemon_instance_id.to_string(),
        project_id: label(START_LABEL_PROJECT_ID),
        session_type: label(START_LABEL_SESSION_TYPE),
        agent: label(START_LABEL_AGENT),
        display_name: label(START_LABEL_DISPLAY_NAME),
        target: label(START_LABEL_TARGET),
        orchestrator_session_id: label(START_LABEL_ORCHESTRATOR_SESSION_ID),
        state: state as i32,
        latest_line: last_line
            .as_ref()
            .map(|line| line.text.clone())
            .unwrap_or_default(),
        error,
        session_id,
        started_unix_ms: handle.created_unix_ms,
        finished_unix_ms: handle.finished_unix_ms().unwrap_or(0),
    }
}

/// The session a succeeded start created: its result names it; its `start.end` log line is the
/// fallback for a task whose result was not recorded.
fn session_id_of(
    handle: &TaskHandle,
    last_line: Option<&tddy_task_handle::task_log::LogLine>,
) -> String {
    if let Some(json) = handle
        .result_json
        .lock()
        .unwrap()
        .as_deref()
        .and_then(|json| serde_json::from_str::<serde_json::Value>(json).ok())
    {
        if let Some(session_id) = json.get("session_id").and_then(|value| value.as_str()) {
            if !session_id.is_empty() {
                return session_id.to_string();
            }
        }
    }
    last_line
        .and_then(|line| line.tag.as_ref())
        .filter(|tag| tag.kind == START_END_TAG)
        .and_then(|tag| tag.attributes.get("session_id"))
        .cloned()
        .unwrap_or_default()
}

/// The starts `peer` lists for itself; a start naming any other daemon is not `peer`'s to
/// report (mirrors `peer_session_listing::own_sessions_of` for sessions).
pub(crate) fn own_starts_of(
    peer: &str,
    listed: Vec<SessionStartEntry>,
) -> impl Iterator<Item = SessionStartEntry> {
    let peer = peer.to_string();
    listed.into_iter().filter(move |s| {
        let own = s.daemon_instance_id == peer;
        if !own {
            log::debug!(
                "WatchSessions: daemon {peer} listed start {} as on daemon {:?}; dropped",
                s.task_id,
                s.daemon_instance_id
            );
        }
        own
    })
}

/// Whether any of `starts` is still running — the only state that holds a peer at the
/// pacing floor (`#start-tab` 6/8).
pub(crate) fn any_start_running(starts: &[SessionStartEntry]) -> bool {
    starts
        .iter()
        .any(|s| s.state == SessionStartState::SessionStartRunning as i32)
}

/// `starts` without the succeeded ones whose session `sessions` already lists.
pub fn starts_still_becoming_sessions(
    starts: Vec<SessionStartEntry>,
    sessions: &[SessionEntry],
) -> Vec<SessionStartEntry> {
    let listed: HashSet<(&str, &str)> = sessions
        .iter()
        .map(|session| {
            (
                session.daemon_instance_id.as_str(),
                session.session_id.as_str(),
            )
        })
        .collect();
    starts
        .into_iter()
        .filter(|start| {
            start.state != SessionStartState::SessionStartSucceeded as i32
                || start.session_id.is_empty()
                || !listed.contains(&(start.daemon_instance_id.as_str(), start.session_id.as_str()))
        })
        .collect()
}

/// Nudges `feed` whenever `registry` gains or loses a task, and while a start runs, whenever its log
/// gains a line — at most once a second per start.
pub fn spawn_start_nudger(feed: &Arc<SessionListFeed>, registry: Arc<dyn Tasks>) {
    let weak = Arc::downgrade(feed);
    tokio::spawn(async move {
        let mut events = registry.subscribe_list();
        let followed: Arc<Mutex<HashSet<String>>> = Arc::new(Mutex::new(HashSet::new()));
        for handle in registry.list().await {
            follow_start(&weak, &followed, &handle);
        }
        loop {
            match events.recv().await {
                Ok(TaskRegistryEvent::Added(handle) | TaskRegistryEvent::Updated(handle)) => {
                    let Some(feed) = weak.upgrade() else { return };
                    feed.nudge();
                    follow_start(&weak, &followed, &handle);
                }
                Ok(TaskRegistryEvent::Removed(_)) => {
                    let Some(feed) = weak.upgrade() else { return };
                    feed.nudge();
                }
                Err(RecvError::Lagged(_)) => {
                    let Some(feed) = weak.upgrade() else { return };
                    feed.nudge();
                }
                Err(RecvError::Closed) => return,
            }
        }
    });
}

/// Follow one running start's log, nudging its feed at most once a second while it runs.
fn follow_start(
    feed: &std::sync::Weak<SessionListFeed>,
    followed: &Arc<Mutex<HashSet<String>>>,
    handle: &Arc<TaskHandle>,
) {
    if handle.kind != START_TASK_KIND || handle.status().is_terminal() {
        return;
    }
    let Some(log) = handle.log() else { return };
    let task_id = handle.id.0.clone();
    {
        let mut followed = followed.lock().unwrap();
        if !followed.insert(task_id.clone()) {
            return;
        }
    }
    let weak = feed.clone();
    let followed = Arc::clone(followed);
    let status = handle.status_watch();
    tokio::spawn(async move {
        let mut lines = log.subscribe();
        let mut last_nudge: Option<Instant> = None;
        loop {
            if status.borrow().is_terminal() {
                break;
            }
            match lines.recv().await {
                Ok(_) => {
                    if let Some(last) = last_nudge {
                        let elapsed = last.elapsed();
                        if elapsed < Duration::from_secs(1) {
                            tokio::time::sleep(Duration::from_secs(1) - elapsed).await;
                            while lines.try_recv().is_ok() {}
                        }
                    }
                    let Some(feed) = weak.upgrade() else { break };
                    feed.nudge();
                    last_nudge = Some(Instant::now());
                }
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => break,
            }
        }
        followed.lock().unwrap().remove(&task_id);
    });
}
