//! `work_item_report` (`#queue-truth` 11/12): a session reports its progress to **its own** item.
//!
//! - A queue held on **this** host: the call runs on the stack-tool path, which checks that the
//!   caller is the session the item addresses ([`may_report_to`]), then writes the report through the
//!   port the daemon attaches ([`QueueSessionReports`]) and answers once it is written.
//! - A queue held on **another** host: the call is not forwarded whole — a forwarded call is lost when
//!   that host is down. The session's own record names its orchestrator's queue and host, so the
//!   report is written for *that* item through the same port, which sends it to the queue's host
//!   now and keeps it in the outbox until that host has it ([`run_on_another_host`]).

use std::sync::Arc;

use serde_json::{json, Value};
use tddy_changeset_format::changeset::BadgeTone;
use tddy_tool_engine_session_tools::work_item_report_tools::{ReportBadgeArg, ReportCallArgs};
use tddy_tool_engine_session_tools::work_queue_access::may_report_to;
use tddy_tool_engine_session_tools::work_queue_tools::WorkQueueOp;
use tddy_work_queue_api::api::state_sync::{
    QueueSessionReports, RoutedItemRef, RoutedItemResolver, SessionItemRef,
};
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
    let report = item_report_of(status, note, badges)?;
    let item = RoutedItemRef {
        item: SessionItemRef {
            queue_owner_session_id: queue_id.to_string(),
            item_id: item_id.clone(),
        },
        queue_daemon_instance_id: String::new(),
    };
    let changes = reports
        .report(os_user, &item, caller_session_id, &report)
        .await
        .map_err(|e| e.to_string())?;
    Ok(json!({ "item_id": item_id, "reported": true, "changes": changes.len() }))
}

/// The report a call's status, note and badges make; a badge's tone defaults to `info`.
fn item_report_of(
    status: Option<String>,
    note: Option<String>,
    badges: Vec<ReportBadgeArg>,
) -> Result<ItemReport, String> {
    Ok(ItemReport {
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
    })
}

/// Report for `caller_session_id` to the queue another host holds, which the call named as
/// `named`: the item is the one the session's own record links it to, and the call must name that
/// queue and host — a session reports to its own item only. The queue's host picks the item out of
/// its queue by the session (`session:<id>`), so the item id the call gave is not what is written.
pub(super) async fn run_on_another_host(
    reports: &Arc<dyn QueueSessionReports>,
    items: &dyn RoutedItemResolver,
    os_user: &str,
    caller_session_id: &str,
    named: ReportCallArgs,
) -> Result<Value, String> {
    let own = items.routed_item_of(caller_session_id).ok_or_else(|| {
        format!(
            "session {caller_session_id} works no work item: its record names no orchestrator to report to"
        )
    })?;
    let (queue_id, host) = (
        named.queue_id.unwrap_or_default(),
        named.daemon_instance_id.unwrap_or_default(),
    );
    if own.item.queue_owner_session_id != queue_id || own.queue_daemon_instance_id != host {
        return Err(format!(
            "session {caller_session_id} works an item of work queue {} on host {}, not of queue {queue_id} on host {host}: a session reports to its own item only",
            own.item.queue_owner_session_id, own.queue_daemon_instance_id
        ));
    }
    let report = item_report_of(named.status, named.note, named.badges)?;
    let changes = reports
        .report(os_user, &own, caller_session_id, &report)
        .await
        .map_err(|e| e.to_string())?;
    Ok(json!({
        "item_id": own.item.item_id,
        "reported": true,
        "host": host,
        "changes": changes.len(),
    }))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;
    use tddy_changeset_format::changeset::QueueChange;
    use tddy_work_queue_api::api::state_sync::StateSyncError;

    use super::*;

    /// The item record of one session.
    struct Own(Option<RoutedItemRef>);

    impl RoutedItemResolver for Own {
        fn routed_item_of(&self, _session_id: &str) -> Option<RoutedItemRef> {
            self.0.clone()
        }
    }

    /// Keeps what it was asked to report, and answers with `answer`.
    struct Reports {
        asked: Mutex<Vec<(RoutedItemRef, String, ItemReport)>>,
        answer: Result<(), StateSyncError>,
    }

    #[async_trait]
    impl QueueSessionReports for Reports {
        async fn report(
            &self,
            _os_user: &str,
            item: &RoutedItemRef,
            session_id: &str,
            report: &ItemReport,
        ) -> Result<Vec<QueueChange>, StateSyncError> {
            self.asked
                .lock()
                .unwrap()
                .push((item.clone(), session_id.to_string(), report.clone()));
            self.answer.clone().map(|()| Vec::new())
        }
    }

    fn reports(answer: Result<(), StateSyncError>) -> Arc<Reports> {
        Arc::new(Reports {
            asked: Mutex::new(Vec::new()),
            answer,
        })
    }

    fn the_item_on_host_a() -> RoutedItemRef {
        RoutedItemRef {
            item: SessionItemRef {
                queue_owner_session_id: "owner".to_string(),
                item_id: "session:worker".to_string(),
            },
            queue_daemon_instance_id: "host-a".to_string(),
        }
    }

    fn a_call(queue: &str, host: &str) -> ReportCallArgs {
        ReportCallArgs {
            queue_id: Some(queue.to_string()),
            item_id: Some("n11".to_string()),
            daemon_instance_id: Some(host.to_string()),
            status: Some("red phase done".to_string()),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn a_report_is_written_for_the_item_the_sessions_own_record_links() {
        let port = reports(Ok(()));
        let keeping: Arc<dyn QueueSessionReports> = port.clone();

        let answered = run_on_another_host(
            &keeping,
            &Own(Some(the_item_on_host_a())),
            "ada",
            "worker",
            a_call("owner", "host-a"),
        )
        .await
        .unwrap();

        assert_eq!(
            (
                answered["reported"].clone(),
                port.asked.lock().unwrap().clone()
            ),
            (
                json!(true),
                vec![(
                    the_item_on_host_a(),
                    "worker".to_string(),
                    ItemReport {
                        status: Some("red phase done".to_string()),
                        ..Default::default()
                    }
                )]
            )
        );
    }

    #[tokio::test]
    async fn a_call_naming_another_queue_or_host_than_the_sessions_own_is_refused() {
        let port = reports(Ok(()));
        let keeping: Arc<dyn QueueSessionReports> = port.clone();

        let mut refused = Vec::new();
        for (queue, host) in [("other-owner", "host-a"), ("owner", "host-b")] {
            refused.push(
                run_on_another_host(
                    &keeping,
                    &Own(Some(the_item_on_host_a())),
                    "ada",
                    "worker",
                    a_call(queue, host),
                )
                .await
                .is_err(),
            );
        }

        assert_eq!(
            (refused, port.asked.lock().unwrap().len()),
            (vec![true, true], 0)
        );
    }

    #[tokio::test]
    async fn a_session_that_works_no_item_is_refused() {
        let keeping: Arc<dyn QueueSessionReports> = reports(Ok(()));

        let refused = run_on_another_host(
            &keeping,
            &Own(None),
            "ada",
            "worker",
            a_call("owner", "host-a"),
        )
        .await
        .unwrap_err();

        assert!(refused.contains("works no work item"), "{refused}");
    }

    #[tokio::test]
    async fn a_host_that_did_not_take_the_report_fails_the_call_with_the_reason() {
        let keeping: Arc<dyn QueueSessionReports> = reports(Err(StateSyncError::Refused(
            "queue host host-a did not take the report: connection refused".to_string(),
        )));

        let refused = run_on_another_host(
            &keeping,
            &Own(Some(the_item_on_host_a())),
            "ada",
            "worker",
            a_call("owner", "host-a"),
        )
        .await
        .unwrap_err();

        assert!(refused.contains("connection refused"), "{refused}");
    }
}
