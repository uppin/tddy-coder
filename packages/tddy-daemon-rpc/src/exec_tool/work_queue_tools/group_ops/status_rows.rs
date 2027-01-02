use tddy_service_interface::proto::work_queue::GroupRollupView;

use tddy_service_interface::proto::work_queue::PrStatusView;

use tddy_changeset_format::changeset::WorkQueue;

use serde_json::{json, Value};

use tddy_service_interface::proto::work_queue::WorkItemStatus;

use tddy_work_queue_api::api::engine::WorkQueueEngine;

/// One member's row, the shape a `work_queue_status` row carries.
pub(crate) fn member_row(status: &WorkItemStatus) -> Value {
    json!({
        "item_id": status.item_id,
        "pr": status.pr.as_ref().map(|pr| json!({
            "exists": pr.exists,
            "number": pr.number,
            "url": pr.url,
            "state": pr.state,
        })),
        "has_checks": status.has_checks,
        "checks_running": status.checks_running,
        "checks_failed": status.checks_failed,
        "checks_succeeded": status.checks_succeeded,
        "wave": status.wave,
        "binding_needs": status.binding_needs,
    })
}

/// The status rows of the stored record alone — the phase each item's recorded `pr_status` (or its
/// assigned PR's existence) carries, its wave and binding needs, no live PR state and no checks —
/// the way `work_queue_status` answers when the inbox is unavailable. Each group's roll-up is
/// folded from these rows.
pub(crate) fn stored_status_rows(
    engine: &dyn WorkQueueEngine,
    queue: &WorkQueue,
) -> Vec<WorkItemStatus> {
    let derived = tddy_work_queue_rules::waves::queue_waves(
        &tddy_work_queue_rules::waves::wave_items(queue),
        &tddy_work_queue_rules::lineage::dependencies_of(queue),
        &tddy_work_queue_rules::waves::merged_items(queue),
    )
    .ok();
    let mut rows: Vec<WorkItemStatus> = queue
        .nodes
        .iter()
        .map(|item| {
            let pr_exists = item.pr.is_some() || item.pr_status.is_some();
            WorkItemStatus {
                item_id: item.node_id.clone(),
                pr: Some(PrStatusView {
                    exists: pr_exists,
                    number: item.pr.as_ref().map_or(0, |pr| pr.number),
                    url: item
                        .pr
                        .as_ref()
                        .map_or_else(String::new, |pr| pr.url.clone()),
                    ..Default::default()
                }),
                wave: derived
                    .as_ref()
                    .and_then(|derived| {
                        derived
                            .waves
                            .iter()
                            .position(|wave| wave.contains(&item.node_id))
                    })
                    .map_or(0, |index| index as u32 + 1),
                binding_needs: derived
                    .as_ref()
                    .and_then(|derived| {
                        derived.readiness.iter().find(|(id, _)| id == &item.node_id)
                    })
                    .map(|(_, needs)| needs.clone())
                    .unwrap_or_default(),
                holds: tddy_work_queue_rules::readiness_holds::hold_texts(item),
                ..Default::default()
            }
        })
        .collect();
    engine.attach_to_rows(queue, derived.as_ref(), &mut rows);
    rows
}

/// The roll-up as the answer carries it.
pub(crate) fn rollup_json(view: &GroupRollupView) -> Value {
    json!({
        "phase": view.phase,
        "member_count": view.member_count,
        "merged": view.merged,
        "open": view.open,
        "planned": view.planned,
        "closed": view.closed,
        "checks_running": view.checks_running,
        "checks_failed": view.checks_failed,
        "checks_succeeded": view.checks_succeeded,
        "attention": view.attention.iter().map(|attention| json!({
            "item_id": attention.item_id,
            "reason": attention.reason,
        })).collect::<Vec<_>>(),
    })
}
