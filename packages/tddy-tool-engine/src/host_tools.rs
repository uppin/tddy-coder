//! `ListHosts`, `AddHost`, `RemoveHost`, `StartHost`, `StopHost`, `ScheduleHostShutdown`,
//! `PutHostLaunchScript`, `GetHostLaunchScripts`, `GetHostLaunchScriptExample`,
//! `InstallHostLaunchScripts`, `ProbeHostLaunchScripts`, `PutHostWorktreeLaunchScript`,
//! `GetHostWorktreeLaunchScripts`: a project-home session works its hosts roster — what each
//! host is doing, adding and removing hosts, starting and stopping them (the answer names the
//! task to follow with `ReadTaskOutput` / `WaitForTask`), setting, extending or cancelling a
//! scheduled shutdown, and caching bash launch scripts per host (starting from the shipped
//! example) and per repository worktree set. An operation a host
//! does not advertise is refused with the provider's reason.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-tools.md

use async_trait::async_trait;
use serde_json::{json, Value};
use tddy_worktree_service_rules::session_target::HomeCaller;

use tddy_tool_engine_contract::{ToolDef, ToolOutcome};
use tddy_tool_engine_session_tools::tool_def::tool_def;

pub const LIST_HOSTS: &str = "ListHosts";
pub const ADD_HOST: &str = "AddHost";
pub const REMOVE_HOST: &str = "RemoveHost";
pub const START_HOST: &str = "StartHost";
pub const STOP_HOST: &str = "StopHost";
pub const SCHEDULE_HOST_SHUTDOWN: &str = "ScheduleHostShutdown";
pub const PUT_HOST_LAUNCH_SCRIPT: &str = "PutHostLaunchScript";
pub const GET_HOST_LAUNCH_SCRIPTS: &str = "GetHostLaunchScripts";
pub const GET_HOST_LAUNCH_SCRIPT_EXAMPLE: &str = "GetHostLaunchScriptExample";
pub const INSTALL_HOST_LAUNCH_SCRIPTS: &str = "InstallHostLaunchScripts";
pub const PROBE_HOST_LAUNCH_SCRIPTS: &str = "ProbeHostLaunchScripts";
pub const PUT_HOST_WORKTREE_LAUNCH_SCRIPT: &str = "PutHostWorktreeLaunchScript";
pub const GET_HOST_WORKTREE_LAUNCH_SCRIPTS: &str = "GetHostWorktreeLaunchScripts";

/// The thirteen host tools, in the order the catalog lists them.
pub const HOST_TOOL_NAMES: [&str; 13] = [
    LIST_HOSTS,
    ADD_HOST,
    REMOVE_HOST,
    START_HOST,
    STOP_HOST,
    SCHEDULE_HOST_SHUTDOWN,
    PUT_HOST_LAUNCH_SCRIPT,
    GET_HOST_LAUNCH_SCRIPTS,
    GET_HOST_LAUNCH_SCRIPT_EXAMPLE,
    INSTALL_HOST_LAUNCH_SCRIPTS,
    PROBE_HOST_LAUNCH_SCRIPTS,
    PUT_HOST_WORKTREE_LAUNCH_SCRIPT,
    GET_HOST_WORKTREE_LAUNCH_SCRIPTS,
];

/// The refusal of a port that keeps no hosts roster.
pub const NO_HOSTS: &str = "this host keeps no hosts roster";

/// The refusal of an operation on a host the caller's roster does not hold.
pub fn not_on_roster(host_id: &str) -> String {
    format!("{host_id} is not on this session's hosts roster")
}

/// Whether `name` is one of the thirteen host tools.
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
    let host_id = host_id_argument(args)?;
    let at_unix_ms = match args.get("at_unix_ms") {
        None | Some(Value::Null) => None,
        Some(value) => Some(value.as_u64().ok_or_else(|| {
            format!("at_unix_ms must be a whole number of milliseconds, not {value}")
        })?),
    };
    let extend_by_ms = match args.get("extend_by_ms") {
        None | Some(Value::Null) => None,
        Some(value) => {
            let by_ms = value.as_u64().ok_or_else(|| {
                format!("extend_by_ms must be a whole number of milliseconds, not {value}")
            })?;
            if by_ms == 0 {
                return Err(
                    "extend_by_ms moves the shutdown at least 1 ms later, not 0".to_string()
                );
            }
            Some(by_ms)
        }
    };
    let cancel = match args.get("cancel") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(cancel)) => *cancel,
        Some(other) => return Err(format!("cancel must be true or false, not {other}")),
    };
    let change = match (at_unix_ms, extend_by_ms, cancel) {
        (Some(at_unix_ms), None, false) => ScheduleShutdown::At(at_unix_ms),
        (None, Some(extend_by_ms), false) => ScheduleShutdown::ExtendBy(extend_by_ms),
        (None, None, true) => ScheduleShutdown::Cancel,
        _ => {
            return Err(
                "ScheduleHostShutdown takes exactly one of at_unix_ms, extend_by_ms, cancel"
                    .to_string(),
            );
        }
    };
    Ok((host_id, change))
}

/// `host_id`: the host the operation names, as `ListHosts` answers it.
fn host_id_argument(args: &Value) -> Result<String, String> {
    match args.get("host_id").and_then(Value::as_str) {
        Some(host_id) if !host_id.trim().is_empty() => Ok(host_id.to_string()),
        _ => Err("host_id is required: the host as ListHosts answers it".to_string()),
    }
}

/// `name`: the launch script's file name on the target, as `GetHostLaunchScripts` answers it.
fn script_name_argument(args: &Value) -> Result<String, String> {
    match args.get("name").and_then(Value::as_str) {
        Some(name) if !name.trim().is_empty() => Ok(name.to_string()),
        _ => Err("name is required: the script's file name on the target".to_string()),
    }
}

/// `body`: the bash launch script to cache for the host.
fn script_body_argument(args: &Value) -> Result<String, String> {
    match args.get("body").and_then(Value::as_str) {
        Some(body) => Ok(body.to_string()),
        _ => Err("body is required: the bash launch script to cache".to_string()),
    }
}

/// `repo`: the repository the worktree script set belongs to, as a clone URL in any
/// spelling — every spelling of one repository shares one set.
fn repo_argument(args: &Value) -> Result<String, String> {
    match args.get("repo").and_then(Value::as_str) {
        Some(repo) if !repo.trim().is_empty() => Ok(repo.to_string()),
        _ => Err("repo is required: the repository's clone URL, in any spelling".to_string()),
    }
}

/// The thirteen tools' definitions.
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
        tool_def(
            PUT_HOST_LAUNCH_SCRIPT,
            "Cache a bash launch script for a host on your roster: stored inline on the roster entry with its SHA-256, replacing any script of the same file name. Start from GetHostLaunchScriptExample and tailor the copy before putting it.",
            json!({ "type": "object", "properties": { "host_id": host_id, "name": { "type": "string", "description": "The script's file name on the target." }, "body": { "type": "string", "description": "The bash script body to cache." } }, "required": ["host_id", "name", "body"] }),
        ),
        tool_def(
            GET_HOST_LAUNCH_SCRIPTS,
            "Read the launch scripts cached for a host on your roster, each with its SHA-256. A host with none answers an empty set.",
            json!({ "type": "object", "properties": { "host_id": host_id }, "required": ["host_id"] }),
        ),
        tool_def(
            GET_HOST_LAUNCH_SCRIPT_EXAMPLE,
            "Read the example launch script for a host's kind (Coder or SSH): a bash starting point with a --probe check. Tailor the copy and cache it with PutHostLaunchScript.",
            json!({ "type": "object", "properties": { "host_id": host_id }, "required": ["host_id"] }),
        ),
        tool_def(
            INSTALL_HOST_LAUNCH_SCRIPTS,
            "Install a host's cached launch scripts into ~/.tddy/bin on that host and probe them there: answers the installed scripts and the probe's output. Starts no agent.",
            json!({ "type": "object", "properties": { "host_id": host_id }, "required": ["host_id"] }),
        ),
        tool_def(
            PROBE_HOST_LAUNCH_SCRIPTS,
            "Run only the installed start script's --probe on a host: answers its output. Starts nothing.",
            json!({ "type": "object", "properties": { "host_id": host_id }, "required": ["host_id"] }),
        ),
        tool_def(
            PUT_HOST_WORKTREE_LAUNCH_SCRIPT,
            "Cache a bash launch script for one repository's worktrees on a host on your roster: installed into <worktree>/.tddy/bin by the one-call start before the agent launches. The repo is keyed by clone URL in any spelling; replaces any script of the same file name in that set.",
            json!({ "type": "object", "properties": { "host_id": host_id, "repo": { "type": "string", "description": "The repository's clone URL, in any spelling." }, "name": { "type": "string", "description": "The script's file name in the worktree bin." }, "body": { "type": "string", "description": "The bash script body to cache." } }, "required": ["host_id", "repo", "name", "body"] }),
        ),
        tool_def(
            GET_HOST_WORKTREE_LAUNCH_SCRIPTS,
            "Read the worktree launch scripts cached for a repository on a host on your roster, with the key the set is stored under. A repository with none answers an empty set.",
            json!({ "type": "object", "properties": { "host_id": host_id, "repo": { "type": "string", "description": "The repository's clone URL, in any spelling." } }, "required": ["host_id", "repo"] }),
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

    async fn put_host_launch_script(
        &self,
        home: &HomeCaller,
        host_id: &str,
        name: &str,
        body: &str,
    ) -> Result<Value, String> {
        let _ = (home, host_id, name, body);
        Err(NO_HOSTS.to_string())
    }

    async fn get_host_launch_scripts(
        &self,
        home: &HomeCaller,
        host_id: &str,
    ) -> Result<Value, String> {
        let _ = (home, host_id);
        Err(NO_HOSTS.to_string())
    }

    async fn get_host_launch_script_example(
        &self,
        home: &HomeCaller,
        host_id: &str,
    ) -> Result<Value, String> {
        let _ = (home, host_id);
        Err(NO_HOSTS.to_string())
    }

    async fn install_host_launch_scripts(
        &self,
        home: &HomeCaller,
        host_id: &str,
    ) -> Result<Value, String> {
        let _ = (home, host_id);
        Err(NO_HOSTS.to_string())
    }

    async fn probe_host_launch_scripts(
        &self,
        home: &HomeCaller,
        host_id: &str,
    ) -> Result<Value, String> {
        let _ = (home, host_id);
        Err(NO_HOSTS.to_string())
    }

    async fn put_host_worktree_launch_script(
        &self,
        home: &HomeCaller,
        host_id: &str,
        repo: &str,
        name: &str,
        body: &str,
    ) -> Result<Value, String> {
        let _ = (home, host_id, repo, name, body);
        Err(NO_HOSTS.to_string())
    }

    async fn get_host_worktree_launch_scripts(
        &self,
        home: &HomeCaller,
        host_id: &str,
        repo: &str,
    ) -> Result<Value, String> {
        let _ = (home, host_id, repo);
        Err(NO_HOSTS.to_string())
    }
}

/// Read `args_json` for `tool_name` and run it on `port`. A malformed call — an unknown tool, an
/// unparseable `args_json`, a missing `host_id`, a `ScheduleHostShutdown` without exactly one
/// change — is refused naming it, and the port is not asked. A refusal the port answers travels
/// verbatim: the provider's reason is the answer.
pub async fn execute_host_tool(
    port: &dyn HostToolPort,
    home: &HomeCaller,
    tool_name: &str,
    args_json: &str,
) -> ToolOutcome {
    match answer(port, home, tool_name, args_json).await {
        Ok(value) => ToolOutcome::ok(value.to_string()),
        Err(message) => ToolOutcome::err(message),
    }
}

/// The JSON `tool_name` answers for `args_json`, from the port.
async fn answer(
    port: &dyn HostToolPort,
    home: &HomeCaller,
    tool_name: &str,
    args_json: &str,
) -> Result<Value, String> {
    if !is_host_tool(tool_name) {
        return Err(format!("unknown host tool: {tool_name}"));
    }
    let args: Value =
        serde_json::from_str(args_json).map_err(|e| format!("invalid args_json: {e}"))?;
    match tool_name {
        LIST_HOSTS => port.list_hosts(home).await,
        ADD_HOST => {
            let host_id = host_id_argument(&args)?;
            port.add_host(home, &host_id).await
        }
        REMOVE_HOST => {
            let host_id = host_id_argument(&args)?;
            port.remove_host(home, &host_id).await
        }
        START_HOST => {
            let host_id = host_id_argument(&args)?;
            port.start_host(home, &host_id).await
        }
        STOP_HOST => {
            let host_id = host_id_argument(&args)?;
            port.stop_host(home, &host_id).await
        }
        SCHEDULE_HOST_SHUTDOWN => {
            let (host_id, change) = schedule_args_of(&args)?;
            port.schedule_host_shutdown(home, &host_id, change).await
        }
        PUT_HOST_LAUNCH_SCRIPT => {
            let host_id = host_id_argument(&args)?;
            let name = script_name_argument(&args)?;
            let body = script_body_argument(&args)?;
            port.put_host_launch_script(home, &host_id, &name, &body)
                .await
        }
        GET_HOST_LAUNCH_SCRIPTS => {
            let host_id = host_id_argument(&args)?;
            port.get_host_launch_scripts(home, &host_id).await
        }
        GET_HOST_LAUNCH_SCRIPT_EXAMPLE => {
            let host_id = host_id_argument(&args)?;
            port.get_host_launch_script_example(home, &host_id).await
        }
        INSTALL_HOST_LAUNCH_SCRIPTS => {
            let host_id = host_id_argument(&args)?;
            port.install_host_launch_scripts(home, &host_id).await
        }
        PROBE_HOST_LAUNCH_SCRIPTS => {
            let host_id = host_id_argument(&args)?;
            port.probe_host_launch_scripts(home, &host_id).await
        }
        PUT_HOST_WORKTREE_LAUNCH_SCRIPT => {
            let host_id = host_id_argument(&args)?;
            let repo = repo_argument(&args)?;
            let name = script_name_argument(&args)?;
            let body = script_body_argument(&args)?;
            port.put_host_worktree_launch_script(home, &host_id, &repo, &name, &body)
                .await
        }
        GET_HOST_WORKTREE_LAUNCH_SCRIPTS => {
            let host_id = host_id_argument(&args)?;
            let repo = repo_argument(&args)?;
            port.get_host_worktree_launch_scripts(home, &host_id, &repo)
                .await
        }
        _ => Err(format!("unknown host tool: {tool_name}")),
    }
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
    fn the_thirteen_host_tools_are_listed_in_catalog_order() {
        // When
        let names: Vec<String> = host_tool_defs().into_iter().map(|d| d.name).collect();

        // Then
        assert_eq!(names, HOST_TOOL_NAMES.map(String::from).to_vec());
    }

    #[test]
    fn the_launch_script_tools_are_host_tools() {
        // When the seven launch-script tools are asked about
        let verdicts = [
            is_host_tool(PUT_HOST_LAUNCH_SCRIPT),
            is_host_tool(GET_HOST_LAUNCH_SCRIPTS),
            is_host_tool(GET_HOST_LAUNCH_SCRIPT_EXAMPLE),
            is_host_tool(INSTALL_HOST_LAUNCH_SCRIPTS),
            is_host_tool(PROBE_HOST_LAUNCH_SCRIPTS),
            is_host_tool(PUT_HOST_WORKTREE_LAUNCH_SCRIPT),
            is_host_tool(GET_HOST_WORKTREE_LAUNCH_SCRIPTS),
        ];

        // Then each is a host tool
        assert_eq!(verdicts, [true, true, true, true, true, true, true]);
    }

    #[tokio::test]
    async fn put_host_launch_script_without_a_body_is_refused_before_the_port() {
        // Given a port that must never be asked
        let port = NeverAsked;
        let home = HomeCaller {
            session_id: "s".to_string(),
            project_id: "p".to_string(),
        };

        // When the put names no body
        let outcome = execute_host_tool(
            &port,
            &home,
            PUT_HOST_LAUNCH_SCRIPT,
            &json!({ "host_id": "h", "name": "tddy-start-session" }).to_string(),
        )
        .await;

        // Then it is refused, naming the missing body
        assert!(outcome.is_error);
        assert!(
            outcome.error_message.contains("body is required"),
            "{}",
            outcome.error_message
        );
    }

    #[tokio::test]
    async fn install_host_launch_scripts_without_a_host_is_refused_before_the_port() {
        // Given a port that must never be asked
        let port = NeverAsked;
        let home = HomeCaller {
            session_id: "s".to_string(),
            project_id: "p".to_string(),
        };

        // When the install names no host
        let outcome = execute_host_tool(&port, &home, INSTALL_HOST_LAUNCH_SCRIPTS, "{}").await;

        // Then it is refused, naming the missing host
        assert!(outcome.is_error);
        assert!(
            outcome.error_message.contains("host_id is required"),
            "{}",
            outcome.error_message
        );
    }

    #[tokio::test]
    async fn probe_host_launch_scripts_without_a_host_is_refused_before_the_port() {
        // Given a port that must never be asked
        let port = NeverAsked;
        let home = HomeCaller {
            session_id: "s".to_string(),
            project_id: "p".to_string(),
        };

        // When the probe names no host
        let outcome = execute_host_tool(&port, &home, PROBE_HOST_LAUNCH_SCRIPTS, "{}").await;

        // Then it is refused, naming the missing host
        assert!(outcome.is_error);
        assert!(
            outcome.error_message.contains("host_id is required"),
            "{}",
            outcome.error_message
        );
    }

    /// A port that fails any call: reaching it means the dispatch did not refuse first.
    struct NeverAsked;

    #[async_trait::async_trait]
    impl HostToolPort for NeverAsked {
        async fn list_hosts(&self, _home: &HomeCaller) -> Result<Value, String> {
            panic!("the port must not be asked");
        }
    }
}
