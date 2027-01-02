use serde_json::{json, Value};

/// The [`TARGET_DAEMON_INSTANCE_ID`](tddy_tool_engine_session_tools::target_host::TARGET_DAEMON_INSTANCE_ID)
/// property every target tool's schema carries.
pub(crate) fn target_host_property() -> Value {
    json!({
        "type": "string",
        "description": "The host the session runs on, as ListProjectSessions reports it in its daemon_instance_id; empty for this host."
    })
}
