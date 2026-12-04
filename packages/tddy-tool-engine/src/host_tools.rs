//! `ListHosts`, `AddHost`, `RemoveHost`, `StartHost`, `StopHost`, `ScheduleHostShutdown`: a
//! project-home session works its hosts roster — what each host is doing, adding and removing
//! hosts, starting and stopping them (the answer names the task to follow with `ReadTaskOutput` /
//! `WaitForTask`), and setting, extending or cancelling a scheduled shutdown. An operation a host
//! does not advertise is refused with the provider's reason.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-tools.md

use async_trait::async_trait;
use serde_json::{json, Value};
use tddy_worktree_service::session_target::HomeCaller;

use crate::catalog::ToolDef;
use crate::project_home_catalogue::tool_def;
use crate::ToolOutcome;

pub const LIST_HOSTS: &str = "ListHosts";
pub const ADD_HOST: &str = "AddHost";
pub const REMOVE_HOST: &str = "RemoveHost";
pub const START_HOST: &str = "StartHost";
pub const STOP_HOST: &str = "StopHost";
pub const SCHEDULE_HOST_SHUTDOWN: &str = "ScheduleHostShutdown";

/// The six host tools, in the order the catalog lists them.
pub const HOST_TOOL_NAMES: [&str; 6] = [
    LIST_HOSTS,
    ADD_HOST,
    REMOVE_HOST,
    START_HOST,
    STOP_HOST,
    SCHEDULE_HOST_SHUTDOWN,
];

/// The refusal of a port that keeps no hosts roster.
pub const NO_HOSTS: &str = "this host keeps no hosts roster";

/// The refusal of an operation on a host the caller's roster does not hold.
pub fn not_on_roster(host_id: &str) -> String {
    format!("{host_id} is not on this session's hosts roster")
}

/// Whether `name` is one of the six host tools.
pub fn is_host_tool(name: &str) -> bool {
    HOST_TOOL_NAMES.contains(&name)
}

/// What `ScheduleHostShutdown` does: exactly one of set, extend, cancel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleShutdown {
    At(u64),
    ExtendBy(u64),
    Cancel,
}

/// `ScheduleHostShutdown`'s arguments: `host_id` and exactly one of `at_unix_ms`, `extend_by_ms`,
/// `cancel: true`.
pub fn schedule_args_of(args: &Value) -> Result<(String, ScheduleShutdown), String> {
    let _ = args;
    todo!("TODO(host-tools): implement")
}

/// The six tools' definitions.
pub fn host_tool_defs() -> Vec<ToolDef> {
    let host_id = json!({ "type": "string", "description": "A host id as ListHosts answers it." });
    vec![
        tool_def(
            LIST_HOSTS,
            "List your hosts roster: your own host, your child sessions' and work items' hosts, and the hosts added by hand — each with its reachability, power state, scheduled shutdown, the operations it supports, its running start/stop task and its free disk.",
            json!({ "type": "object", "properties": {} }),
        ),
        tool_def(
            ADD_HOST,
            "Add a host to your roster by hand: a known daemon host or a derived (SSH, Coder, VM) host id.",
            json!({ "type": "object", "properties": { "host_id": host_id }, "required": ["host_id"] }),
        ),
        tool_def(
            REMOVE_HOST,
            "Remove a host from your roster. A removed automatic entry does not come back on its own; AddHost brings it back.",
            json!({ "type": "object", "properties": { "host_id": host_id }, "required": ["host_id"] }),
        ),
        tool_def(
            START_HOST,
            "Start a host on your roster that supports it. Answers the start task's task_id and daemon_instance_id: follow it with ReadTaskOutput or WaitForTask.",
            json!({ "type": "object", "properties": { "host_id": host_id }, "required": ["host_id"] }),
        ),
        tool_def(
            STOP_HOST,
            "Stop a host on your roster that supports it. Answers the stop task, as StartHost does.",
            json!({ "type": "object", "properties": { "host_id": host_id }, "required": ["host_id"] }),
        ),
        tool_def(
            SCHEDULE_HOST_SHUTDOWN,
            "Set (at_unix_ms), extend (extend_by_ms) or cancel (cancel: true) a roster host's scheduled shutdown — exactly one of the three. Answers the host's state after the change.",
            json!({
                "type": "object",
                "properties": {
                    "host_id": host_id,
                    "at_unix_ms": { "type": "integer", "minimum": 0 },
                    "extend_by_ms": { "type": "integer", "minimum": 1 },
                    "cancel": { "type": "boolean" }
                },
                "required": ["host_id"]
            }),
        ),
    ]
}

/// What the host tools run on; every method refuses with [`NO_HOSTS`] until a port serves it.
#[async_trait]
pub trait HostToolPort: Send + Sync {
    async fn list_hosts(&self, home: &HomeCaller) -> Result<Value, String> {
        let _ = home;
        Err(NO_HOSTS.to_string())
    }

    async fn add_host(&self, home: &HomeCaller, host_id: &str) -> Result<Value, String> {
        let _ = (home, host_id);
        Err(NO_HOSTS.to_string())
    }

    async fn remove_host(&self, home: &HomeCaller, host_id: &str) -> Result<Value, String> {
        let _ = (home, host_id);
        Err(NO_HOSTS.to_string())
    }

    async fn start_host(&self, home: &HomeCaller, host_id: &str) -> Result<Value, String> {
        let _ = (home, host_id);
        Err(NO_HOSTS.to_string())
    }

    async fn stop_host(&self, home: &HomeCaller, host_id: &str) -> Result<Value, String> {
        let _ = (home, host_id);
        Err(NO_HOSTS.to_string())
    }

    async fn schedule_host_shutdown(
        &self,
        home: &HomeCaller,
        host_id: &str,
        change: ScheduleShutdown,
    ) -> Result<Value, String> {
        let _ = (home, host_id, change);
        Err(NO_HOSTS.to_string())
    }
}

/// Read `args_json` for `tool_name` and run it on `port`.
pub async fn execute_host_tool(
    port: &dyn HostToolPort,
    home: &HomeCaller,
    tool_name: &str,
    args_json: &str,
) -> ToolOutcome {
    let _ = (port, home, tool_name, args_json);
    todo!("TODO(host-tools): implement")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_host_shutdown_takes_exactly_one_change() {
        // When
        let none = schedule_args_of(&json!({ "host_id": "h" }));
        let two = schedule_args_of(&json!({ "host_id": "h", "at_unix_ms": 5, "cancel": true }));
        let extend = schedule_args_of(&json!({ "host_id": "h", "extend_by_ms": 3_600_000 }));

        // Then
        assert!(none
            .expect_err("no change")
            .contains("exactly one of at_unix_ms, extend_by_ms, cancel"));
        assert!(two
            .expect_err("two changes")
            .contains("exactly one of at_unix_ms, extend_by_ms, cancel"));
        assert_eq!(
            extend,
            Ok(("h".to_string(), ScheduleShutdown::ExtendBy(3_600_000)))
        );
    }

    #[test]
    fn the_six_host_tools_are_listed_in_catalog_order() {
        // When
        let names: Vec<String> = host_tool_defs().into_iter().map(|d| d.name).collect();

        // Then
        assert_eq!(names, HOST_TOOL_NAMES.map(String::from).to_vec());
    }
}
