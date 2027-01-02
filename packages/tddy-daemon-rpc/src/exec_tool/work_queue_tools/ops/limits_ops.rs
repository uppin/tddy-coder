//! `work_queue_set_limits`' answer (`#queue-truth` 6/12): the queue's limits after the write.

use serde_json::{json, Value};
use tddy_changeset_format::changeset::QueueLimits;
use tddy_tool_engine_session_tools::work_queue_limits_tools::LimitsArgs;
use tddy_work_queue_rules::readiness_holds;

use super::OpEnv;

const GIB: u64 = 1 << 30;

/// `work_queue_set_limits`: replace the queue's whole set of limits under the record lock; a set with
/// no limit in it clears them. The holds follow on the daemon's next readiness refresh.
pub(super) fn set_limits(env: &OpEnv, args: LimitsArgs) -> Result<Value, String> {
    let limits = QueueLimits {
        ci_slots: args.ci_slots,
        lane_cap: args.lane_cap,
        disk_floor_bytes: args.disk_floor_gib.map(|gib| gib.saturating_mul(GIB)),
    };
    env.update_queue("set limits", |queue| {
        readiness_holds::set_limits(queue, limits.clone())
    })?;
    Ok(json!({
        "ci_slots": limits.ci_slots,
        "lane_cap": limits.lane_cap,
        "disk_floor_gib": args.disk_floor_gib,
    }))
}
