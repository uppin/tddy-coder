//! A session reports its progress to its own item (`#queue-truth` 11/12) — instead of a message to
//! its orchestrator. The report is `report.*` signals through the routed door, so it reaches a queue
//! on another daemon too; the call answers only once the queue's daemon has it.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_changeset_api::api::changeset::QueueChange;
use tddy_work_queue_rules::item_reports::{report_writes, ItemReport};

use super::RoutedStateSync;
use crate::api::state_sync::{QueueSessionReports, RoutedItemRef, SessionItemRef, StateSyncError};

/// The source a report is written as: `session-report:<session id>`.
pub const SESSION_REPORT_SOURCE_PREFIX: &str = "session-report:";

pub struct SessionReports {
    routed: Arc<RoutedStateSync>,
}

impl SessionReports {
    pub fn new(routed: Arc<RoutedStateSync>) -> Self {
        Self { routed }
    }

    /// `session_id` reports `report` on `item`. Whether the session may report to that item is the
    /// tool's check (`may_report_to`), made where the queue is held.
    pub async fn report(
        &self,
        item: &RoutedItemRef,
        session_id: &str,
        report: &ItemReport,
    ) -> Result<Vec<QueueChange>, StateSyncError> {
        let writes = report_writes(report)
            .map_err(|refusal| StateSyncError::Refused(refusal.to_string()))?;
        self.routed
            .apply_confirmed(
                item,
                &writes,
                &format!("{SESSION_REPORT_SOURCE_PREFIX}{session_id}"),
            )
            .await
    }
}

/// The routing door of each OS user's queues on this daemon — what the daemon fills.
pub trait RoutedDoors: Send + Sync {
    /// `os_user`'s routing door; `None` for a user with no sessions base here.
    fn routed_for(&self, os_user: &str) -> Option<Arc<RoutedStateSync>>;
}

/// [`QueueSessionReports`] over the routing doors a host keeps: a report on a queue held here is
/// written through the user's door, and answers once it is written.
pub struct HostSessionReports {
    doors: Arc<dyn RoutedDoors>,
}

impl HostSessionReports {
    pub fn new(doors: Arc<dyn RoutedDoors>) -> Self {
        Self { doors }
    }
}

#[async_trait]
impl QueueSessionReports for HostSessionReports {
    async fn report(
        &self,
        os_user: &str,
        item: &SessionItemRef,
        session_id: &str,
        report: &ItemReport,
    ) -> Result<Vec<QueueChange>, StateSyncError> {
        let routed = self.doors.routed_for(os_user).ok_or_else(|| {
            StateSyncError::Store(format!("OS user {os_user} holds no work queues here"))
        })?;
        let held_here = RoutedItemRef {
            item: item.clone(),
            queue_daemon_instance_id: String::new(),
        };
        SessionReports::new(routed)
            .report(&held_here, session_id, report)
            .await
    }
}
