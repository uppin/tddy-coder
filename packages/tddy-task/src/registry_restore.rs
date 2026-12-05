use crate::registry::TaskRegistry;
use crate::registry::LOG_CHANNEL_ID;
use crate::task::ChannelKind;
use crate::task::Retention;
use crate::task::TaskHandle;
use crate::task::TaskStatus;
use crate::task_channel::TaskChannel;
use crate::task_log::{TaskLog, TaskLogError, DEFAULT_LOG_CAP_BYTES};
use crate::task_store::DAEMON_RESTARTED;
use crate::task_store::KEPT_TASK_TTL;
use std::sync::Arc;

/// The status a restored task registers with: what the store recorded, or `daemon restarted` when
/// its registry stopped before the task finished.
pub(crate) fn restored_status(stored: &TaskStatus) -> TaskStatus {
    match stored {
        TaskStatus::Pending | TaskStatus::Running => TaskStatus::Failed {
            message: DAEMON_RESTARTED.to_string(),
        },
        terminal => terminal.clone(),
    }
}

impl TaskRegistry {
    /// Register the kept tasks found in the store as finished tasks; answers how many.
    pub async fn restore_kept(&self) -> Result<usize, TaskLogError> {
        let store = self
            .store
            .clone()
            .ok_or_else(|| TaskLogError::Io("the registry has no task store".to_string()))?;
        let now_ms = crate::task_log::now_unix_ms();
        let mut restored = 0usize;
        for record in store.list_tasks()? {
            let finished_ms = record.finished_unix_ms.unwrap_or(now_ms);
            if now_ms.saturating_sub(finished_ms) >= KEPT_TASK_TTL.as_millis() as u64 {
                store.drop_task(&record.task_id)?;
                continue;
            }
            let log = Arc::new(TaskLog::persisted(
                store.fs(),
                store.log_path(&record.task_id),
                DEFAULT_LOG_CAP_BYTES,
            )?);
            let channel = TaskChannel::output_only(LOG_CHANNEL_ID, "line log", ChannelKind::Log);
            let (handle, status_rx) = TaskHandle::with_spec(
                record.task_id.clone(),
                record.session_id.clone(),
                record.kind.clone(),
                vec![channel],
                record.labels.clone(),
                Retention::Kept,
                Some(log),
            );
            if let Some(finished_ms) = record.finished_unix_ms {
                handle.seed_finished_unix_ms(finished_ms);
            }
            handle.set_running();
            handle.set_terminal(restored_status(&record.status));
            self.register_terminal(handle, status_rx).await;
            restored += 1;
        }
        Ok(restored)
    }
}
