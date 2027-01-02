//! The host a tool's target runs on, as its arguments name it.

use serde_json::Value;

/// The argument every project-home target tool takes to name the host its target runs on. Empty or
/// absent is this host.
pub const TARGET_DAEMON_INSTANCE_ID: &str = "daemon_instance_id";

/// The host `args_json` names in [`TARGET_DAEMON_INSTANCE_ID`], or `None` for this host (the
/// argument absent or empty, or `args_json` not an object).
pub fn target_daemon_instance_id(args_json: &str) -> Option<String> {
    let args: Value = serde_json::from_str(args_json).ok()?;
    let host = args.get(TARGET_DAEMON_INSTANCE_ID)?.as_str()?.trim();
    (!host.is_empty()).then(|| host.to_string())
}
