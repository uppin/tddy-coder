//! `work_item_report` (`#queue-truth` 11/12): a session reports its progress to **its own** item. The
//! call runs on the host that holds the queue (a call naming a queue on another host is forwarded
//! there whole), which checks that the caller is the session the item addresses, then writes the
//! report through the port the daemon attaches ([`QueueSessionReports`]) and answers once it is
//! written.

use std::sync::Arc;

use serde_json::{json, Value};
use tddy_changeset_format::changeset::BadgeTone;
use tddy_tool_engine::work_queue_access::may_report_to;
use tddy_tool_engine::work_queue_tools::WorkQueueOp;
use tddy_work_queue_api::api::state_sync::{QueueSessionReports, SessionItemRef};
use tddy_work_queue_rules::item_reports::{ItemReport, ReportBadge};

use super::ops::OpEnv;

/// Run `op` (a report) for `caller_session_id` on `queue_id`'s queue through `reports`.
pub(super) async fn run(
    reports: &Arc<dyn QueueSessionReports>,
    env: &OpEnv,
    os_user: &str,
    caller_session_id: &str,
    queue_id: &str,
    op: WorkQueueOp,
) -> Result<Value, String> {
    let WorkQueueOp::Report {
        item_id,
        status,
        note,
        badges,
    } = op
    else {
        return Err("not a report".to_string());
    };
    let record = env
        .store
        .read(&env.project_id, queue_id)
        .map_err(|e| e.to_string())?;
    if !may_report_to(caller_session_id, &record.stack, &item_id) {
        return Err(format!(
            "session {caller_session_id} does not work item {item_id} of work queue {queue_id}: a session reports to its own item only"
        ));
    }
    let report = ItemReport {
        status,
        note,
        badges: badges
            .into_iter()
            .map(|badge| {
                Ok(ReportBadge {
                    tone: match badge.tone.as_deref() {
                        None | Some("") => BadgeTone::Info,
                        Some(tone) => crate::work_queue::parse_tone(tone)
                            .map_err(|status| status.message().to_string())?,
                    },
                    key: badge.key,
                    text: badge.text,
                })
            })
            .collect::<Result<_, String>>()?,
    };
    let item = SessionItemRef {
        queue_owner_session_id: queue_id.to_string(),
        item_id: item_id.clone(),
    };
    let changes = reports
        .report(os_user, &item, caller_session_id, &report)
        .await
        .map_err(|e| e.to_string())?;
    Ok(json!({ "item_id": item_id, "reported": true, "changes": changes.len() }))
}
