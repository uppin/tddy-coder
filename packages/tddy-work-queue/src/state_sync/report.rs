//! A session reports its progress to its own item (`#queue-truth` 11/12) — instead of a message to
//! its orchestrator. The report is `report.*` signals through the routed door, so it reaches a queue
//! on another daemon too; the call answers only once the queue's daemon has it.

use std::sync::Arc;

use tddy_changeset_api::api::changeset::QueueChange;
use tddy_work_queue_rules::item_reports::ItemReport;

use super::RoutedStateSync;
use crate::api::state_sync::{RoutedItemRef, StateSyncError};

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
        // TODO(session-reports): implement
        let _ = (&self.routed, item, session_id, report);
        Err(StateSyncError::Refused("not implemented yet".to_string()))
    }
}
