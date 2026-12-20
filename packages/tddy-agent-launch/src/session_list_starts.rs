//! A session's start in the session list (`#start-tab` 3/8): each start of the caller's that has
//! not become a listed session, read from its kept start task — the task's labels, its state, and
//! the last line of its log (n1's start log, `start_task_log`).
//!
//! A running start is listed; a succeeded one only until the session it created is listed beside
//! it ([`starts_still_becoming_sessions`]); a failed or cancelled one until it is dismissed
//! (`session_start_dismiss`).

use std::sync::Arc;

use tddy_rpc::Status;
use tddy_service::proto::session::{SessionEntry, SessionStartEntry};
use tddy_task::{TaskHandle, TaskRegistry};

use crate::session_list_feed::SessionListFeed;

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
    pub registry: Arc<TaskRegistry>,
    pub os_user: String,
    pub daemon_instance_id: String,
}

#[async_trait::async_trait]
impl StartLister for RegistryStartLister {
    async fn list_starts(&self) -> Result<Vec<SessionStartEntry>, Status> {
        // TODO(list-starts): implement.
        let _ = (&self.registry, &self.os_user, &self.daemon_instance_id);
        Ok(Vec::new())
    }
}

/// `handle`, a start task, as the session list shows it on `daemon_instance_id`: its labels
/// (`start_task_log::START_LABEL_*`), its state, the text of its log's last line, the error of a
/// failed start and the session a succeeded one created (from its `start.end` line), and when it
/// started and finished.
pub fn start_entry_of(handle: &TaskHandle, daemon_instance_id: &str) -> SessionStartEntry {
    // TODO(list-starts): implement.
    let _ = (handle, daemon_instance_id);
    SessionStartEntry::default()
}

/// `starts` without the succeeded ones whose session `sessions` already lists.
pub fn starts_still_becoming_sessions(
    starts: Vec<SessionStartEntry>,
    sessions: &[SessionEntry],
) -> Vec<SessionStartEntry> {
    // TODO(list-starts): implement.
    let _ = sessions;
    starts
}

/// Nudges `feed` whenever `registry` gains or loses a task, and while a start runs, whenever its log
/// gains a line — at most once a second per start.
pub fn spawn_start_nudger(feed: &Arc<SessionListFeed>, registry: Arc<TaskRegistry>) {
    // TODO(list-starts): implement.
    let _ = (feed, registry);
}
