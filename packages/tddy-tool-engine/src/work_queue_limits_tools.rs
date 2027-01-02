//! `work_queue_set_limits` (`#queue-truth` 6/12): the limits that hold a ready item back — CI slots,
//! the lane cap and a disk floor. The owner's call; final name.

use serde_json::json;

use tddy_tool_engine_contract::ToolDef;
use tddy_tool_engine_session_tools::target_host::TARGET_DAEMON_INSTANCE_ID;
use tddy_tool_engine_session_tools::tool_def::tool_def;

pub const WORK_QUEUE_SET_LIMITS: &str = "work_queue_set_limits";

/// The limits tool's name, as a list the registries chain with the other tool-name lists.
pub const WORK_QUEUE_LIMITS_TOOL_NAMES: [&str; 1] = [WORK_QUEUE_SET_LIMITS];

/// What `work_queue_set_limits` sets: the whole set, so an argument left out is no limit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LimitsArgs {
    pub ci_slots: Option<u32>,
    pub lane_cap: Option<u32>,
    pub disk_floor_gib: Option<u64>,
}

/// `work_queue_set_limits { ci_slots?, lane_cap?, disk_floor_gib? }` (with the optional queue).
pub fn work_queue_limits_tool_def() -> ToolDef {
    tool_def(
        WORK_QUEUE_SET_LIMITS,
        "Set the limits that hold a work item back from starting, replacing the queue's whole set (an argument left out is no limit; none at all clears them). A ready item is held — it reads `held: <reason>` in work_queue_waves and work_queue_status — while the queue's checks fill ci_slots, its running sessions fill lane_cap, or the host it would start on has less than disk_floor_gib free or is about to shut down. An item already running or building is never held, and a held item can still be started by hand: holds are readiness, not enforcement.",
        json!({
            "type": "object",
            "properties": {
                TARGET_DAEMON_INSTANCE_ID: {
                    "type": "string",
                    "description": "The host that holds the queue, as work_queue_list reports it; empty for this host."
                },
                "queue_id": {
                    "type": "string",
                    "description": "The work queue — the id of the session that owns it. The calling session's own queue when omitted."
                },
                "ci_slots": {
                    "type": "integer", "minimum": 0,
                    "description": "How many items may have checks queued or running at once."
                },
                "lane_cap": {
                    "type": "integer", "minimum": 0,
                    "description": "How many of the queue's sessions may be running at once."
                },
                "disk_floor_gib": {
                    "type": "integer", "minimum": 0,
                    "description": "The least free disk, in GiB, a host must have for a session to start on it."
                },
            },
            "required": [],
        }),
    )
}
