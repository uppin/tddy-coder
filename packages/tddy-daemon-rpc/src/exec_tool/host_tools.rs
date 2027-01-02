//! The daemon's host tools: `HostToolPort` over this daemon's hosts rosters (`tddy-host-roster`)
//! and the host lifecycle resolver (routed to each host's parent through `HostService` in the
//! daemon wiring). Every operation names a host on the caller's own roster, or is refused.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-tools.md

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{json, Value};
use tddy_host_roster_api::api::launch_scripts::HostLaunchScript;
use tddy_host_roster_api::api::roster_values::{
    DiskReading, Reachability, RosterEntry, RosterHostKind, RosterHostView, RosterOrigin,
};
use tddy_host_roster_api::api::session_roster::SessionHostsRoster;
use tddy_host_service_api::api::host_lifecycle::{
    HostLifecycle, HostLifecycleCapabilities, HostLifecycleResolver, HostLifecycleState, HostPower,
    StartedTask,
};
use tddy_host_service_api::api::host_roster_port::RosterCaller;
use tddy_rpc::Status;
use tddy_service_interface::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_task_api::api::{TaskHandle, Tasks};
use tddy_tool_engine::host_tools::{
    execute_host_tool, not_on_roster, HostToolPort, ScheduleShutdown,
};
use tddy_worktree_service_rules::session_target::HomeCaller;

/// How long a start or stop answer waits for its task to begin — its first log line, or its
/// end — so the answer's "follow it with ReadTaskOutput / WaitForTask" holds at once: the task
/// the answer names is already producing its output. A task that has begun by neither within
/// the bound is answered as it stands, and the orchestrator follows it from there.
const TASK_BEGIN_WAIT: Duration = Duration::from_secs(10);

/// The sources the daemon's host tools run over, attached once by the composition root.
pub struct HostToolSources {
    roster: Arc<dyn SessionHostsRoster>,
    lifecycles: Arc<dyn HostLifecycleResolver>,
    tasks: Arc<dyn Tasks>,
}

impl HostToolSources {
    pub fn new(
        roster: Arc<dyn SessionHostsRoster>,
        lifecycles: Arc<dyn HostLifecycleResolver>,
        tasks: Arc<dyn Tasks>,
    ) -> Self {
        Self {
            roster,
            lifecycles,
            tasks,
        }
    }

    /// The host tools for one caller.
    pub fn tools_for(&self, caller: RosterCaller) -> DaemonHostTools {
        DaemonHostTools::new(
            Arc::clone(&self.roster),
            Arc::clone(&self.lifecycles),
            self.tasks.clone(),
            caller,
        )
    }
}

/// The host tools of this daemon, for one caller.
pub struct DaemonHostTools {
    roster: Arc<dyn SessionHostsRoster>,
    lifecycles: Arc<dyn HostLifecycleResolver>,
    tasks: Arc<dyn Tasks>,
    caller: RosterCaller,
}

impl DaemonHostTools {
    pub fn new(
        roster: Arc<dyn SessionHostsRoster>,
        lifecycles: Arc<dyn HostLifecycleResolver>,
        tasks: Arc<dyn Tasks>,
        caller: RosterCaller,
    ) -> Self {
        Self {
            roster,
            lifecycles,
            tasks,
            caller,
        }
    }

    /// The caller's roster holds `host_id`, or the operation is refused: a host tool works only
    /// on the caller's own roster.
    async fn on_roster(&self, home: &HomeCaller, host_id: &str) -> Result<(), String> {
        let entries = self
            .roster
            .entries(&self.caller, &home.session_id)
            .await
            .map_err(|error| error.to_string())?;
        if entries.iter().any(|entry| entry.host_id == host_id) {
            Ok(())
        } else {
            Err(not_on_roster(host_id))
        }
    }

    /// The lifecycle of `host_id`, resolved for the caller's subject.
    async fn lifecycle_of(&self, host_id: &str) -> Result<Arc<dyn HostLifecycle>, String> {
        self.lifecycles
            .resolve(&self.caller.subject, host_id)
            .await
            .map_err(|error| error.to_string())
    }

    /// The answer a start or stop gives: the task to follow, the daemon holding it, and the
    /// task's state now — answered once the task has begun, so following it with
    /// `ReadTaskOutput` reads what the host is already saying.
    async fn started_json(&self, started: &StartedTask) -> Result<Value, String> {
        let handle = self
            .tasks
            .get_by_str(&started.task_id.0)
            .await
            .ok_or_else(|| {
                format!(
                    "the start task the host answered, {}, cannot be read",
                    started.task_id.0
                )
            })?;
        wait_until_begun(&handle).await;
        Ok(json!({
            "task_id": started.task_id.0,
            "daemon_instance_id": started.daemon_instance_id,
            "state": super::task_tools::status_name(&handle.status()),
        }))
    }
}

/// Wait until `handle`'s task has begun: its log carries its first line, or it has already
/// ended. A task that has done neither within [`TASK_BEGIN_WAIT`] is answered as it stands —
/// the orchestrator follows it from there.
async fn wait_until_begun(handle: &TaskHandle) {
    let Some(log) = handle.log() else {
        return;
    };
    let _ = tokio::time::timeout(TASK_BEGIN_WAIT, async {
        loop {
            if log.next_offset() > 0 || handle.status().is_terminal() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await;
}

/// One roster entry as the tools answer it.
fn entry_json(entry: &RosterEntry) -> Value {
    let mut host = json!({
        "host_id": entry.host_id,
        "label": entry.label,
        "kind": entry.kind,
    });
    match &entry.origin {
        RosterOrigin::Auto { via_sessions } => {
            host["origin"] = json!("auto");
            host["via_session_ids"] = json!(via_sessions);
        }
        RosterOrigin::Manual { added_unix_ms } => {
            host["origin"] = json!("manual");
            host["added_unix_ms"] = json!(added_unix_ms);
        }
    }
    host
}

/// One live entry as the tools answer it: the entry, its reachability, and the live state it
/// was last probed at. A key with nothing to say is left out.
fn host_json(view: &RosterHostView) -> Value {
    let mut host = entry_json(&view.entry);
    host["reachable"] = json!(matches!(view.reachability, Reachability::Reachable));
    if let Reachability::Unreachable(reason) = &view.reachability {
        host["unreachable_reason"] = json!(reason);
    }
    if let Some(lifecycle) = &view.lifecycle {
        let rendered = lifecycle_json(lifecycle);
        let rendered = rendered
            .as_object()
            .expect("a lifecycle renders as an object");
        for (key, value) in rendered {
            host[key.as_str()] = value.clone();
        }
    }
    if let Some(task) = &view.running_task {
        host["running_task"] = json!({
            "task_id": task.task_id,
            "daemon_instance_id": task.daemon_instance_id,
            "kind": task.kind,
        });
    }
    // A measured disk carries its numbers; a daemon too old to measure carries the request to
    // update it; nothing measured says nothing.
    match view.disk {
        DiskReading::Measured(disk) => {
            host["disk"] = json!({
                "free_bytes": disk.free_bytes,
                "total_bytes": disk.total_bytes,
                "low": disk.low,
                "observed_unix_ms": disk.observed_unix_ms,
            });
        }
        DiskReading::NeedsNewerDaemon => {
            host["disk_needs_newer_daemon"] = json!(true);
        }
        DiskReading::NotMeasured => {}
    }
    host
}

/// The power state as the tools name it.
fn power_name(power: &HostPower) -> &'static str {
    match power {
        HostPower::Running => "running",
        HostPower::Stopped => "stopped",
        HostPower::Starting => "starting",
        HostPower::Stopping => "stopping",
        HostPower::Failed(_) => "failed",
        HostPower::Unknown(_) => "unknown",
    }
}

/// The supported operations, in the order the catalogue lists them.
fn operations_of(capabilities: &HostLifecycleCapabilities) -> Vec<&'static str> {
    let mut operations = Vec::new();
    if capabilities.start {
        operations.push("start");
    }
    if capabilities.stop {
        operations.push("stop");
    }
    if capabilities.set_shutdown {
        operations.push("set_shutdown");
    }
    if capabilities.extend_shutdown {
        operations.push("extend_shutdown");
    }
    if capabilities.cancel_shutdown {
        operations.push("cancel_shutdown");
    }
    operations
}

/// A host's last-observed lifecycle as the tools answer it: the power state with the provider's
/// reason when it has one, the scheduled shutdown when one is set, and the supported operations.
fn lifecycle_json(state: &HostLifecycleState) -> Value {
    let mut lifecycle = json!({
        "power": power_name(&state.power),
    });
    if let HostPower::Failed(reason) | HostPower::Unknown(reason) = &state.power {
        lifecycle["power_reason"] = json!(reason);
    }
    if let Some(shutdown_at_unix_ms) = state.shutdown_at_unix_ms {
        lifecycle["shutdown_at_unix_ms"] = json!(shutdown_at_unix_ms);
    }
    lifecycle["operations"] = json!(operations_of(&state.capabilities));
    lifecycle
}

#[async_trait]
impl HostToolPort for DaemonHostTools {
    async fn list_hosts(&self, home: &HomeCaller) -> Result<Value, String> {
        let views = self
            .roster
            .view(&self.caller, &home.session_id)
            .await
            .map_err(|error| error.to_string())?;
        Ok(json!({
            "hosts": views.iter().map(host_json).collect::<Vec<_>>(),
        }))
    }

    async fn add_host(&self, home: &HomeCaller, host_id: &str) -> Result<Value, String> {
        let entry = self
            .roster
            .add(&self.caller, &home.session_id, host_id)
            .await
            .map_err(|error| error.to_string())?;
        Ok(entry_json(&entry))
    }

    async fn remove_host(&self, home: &HomeCaller, host_id: &str) -> Result<Value, String> {
        self.on_roster(home, host_id).await?;
        let removed = self
            .roster
            .remove(&self.caller, &home.session_id, host_id)
            .await
            .map_err(|error| error.to_string())?;
        Ok(json!({ "removed": removed }))
    }

    async fn start_host(&self, home: &HomeCaller, host_id: &str) -> Result<Value, String> {
        self.on_roster(home, host_id).await?;
        let lifecycle = self.lifecycle_of(host_id).await?;
        let started = lifecycle
            .start(self.tasks.as_ref(), &home.session_id)
            .await
            .map_err(|error| error.to_string())?;
        self.started_json(&started).await
    }

    async fn stop_host(&self, home: &HomeCaller, host_id: &str) -> Result<Value, String> {
        self.on_roster(home, host_id).await?;
        let lifecycle = self.lifecycle_of(host_id).await?;
        let stopped = lifecycle
            .stop(self.tasks.as_ref(), &home.session_id)
            .await
            .map_err(|error| error.to_string())?;
        self.started_json(&stopped).await
    }

    async fn schedule_host_shutdown(
        &self,
        home: &HomeCaller,
        host_id: &str,
        change: ScheduleShutdown,
    ) -> Result<Value, String> {
        self.on_roster(home, host_id).await?;
        let lifecycle = self.lifecycle_of(host_id).await?;
        let state = match change {
            ScheduleShutdown::At(at_unix_ms) => lifecycle.set_shutdown(at_unix_ms).await,
            ScheduleShutdown::ExtendBy(by_ms) => lifecycle.extend_shutdown(by_ms).await,
            ScheduleShutdown::Cancel => lifecycle.cancel_shutdown().await,
        }
        .map_err(|error| error.to_string())?;
        Ok(json!({ "state": lifecycle_json(&state) }))
    }

    async fn put_host_launch_script(
        &self,
        home: &HomeCaller,
        host_id: &str,
        name: &str,
        body: &str,
    ) -> Result<Value, String> {
        self.on_roster(home, host_id).await?;
        let stored = self
            .roster
            .put_launch_script(&self.caller, &home.session_id, host_id, name, body)
            .await
            .map_err(|error| error.to_string())?;
        Ok(script_json(&stored))
    }

    async fn get_host_launch_scripts(
        &self,
        home: &HomeCaller,
        host_id: &str,
    ) -> Result<Value, String> {
        self.on_roster(home, host_id).await?;
        let set = self
            .roster
            .launch_script_set(&self.caller, &home.session_id, host_id)
            .await
            .map_err(|error| error.to_string())?;
        Ok(json!({
            "host_id": set.host_id,
            "scripts": set.scripts.iter().map(script_json).collect::<Vec<_>>(),
        }))
    }

    async fn get_host_launch_script_example(
        &self,
        home: &HomeCaller,
        host_id: &str,
    ) -> Result<Value, String> {
        self.on_roster(home, host_id).await?;
        let (body, kind) = self
            .roster
            .launch_script_example(&self.caller, &home.session_id, host_id)
            .await
            .map_err(|error| error.to_string())?;
        Ok(json!({ "body": body, "kind": kind_json(kind) }))
    }

    async fn install_host_launch_scripts(
        &self,
        home: &HomeCaller,
        host_id: &str,
    ) -> Result<Value, String> {
        self.on_roster(home, host_id).await?;
        let (installed, probe_output) = self
            .roster
            .install_launch_scripts(&self.caller, &home.session_id, host_id)
            .await
            .map_err(|error| error.to_string())?;
        Ok(json!({
            "host_id": host_id,
            "installed": installed.iter().map(script_json).collect::<Vec<_>>(),
            "probe_output": probe_output,
        }))
    }

    async fn probe_host_launch_scripts(
        &self,
        home: &HomeCaller,
        host_id: &str,
    ) -> Result<Value, String> {
        self.on_roster(home, host_id).await?;
        let probe_output = self
            .roster
            .probe_launch_scripts(&self.caller, &home.session_id, host_id)
            .await
            .map_err(|error| error.to_string())?;
        Ok(json!({ "host_id": host_id, "probe_output": probe_output }))
    }

    async fn put_host_worktree_launch_script(
        &self,
        home: &HomeCaller,
        host_id: &str,
        repo: &str,
        name: &str,
        body: &str,
    ) -> Result<Value, String> {
        self.on_roster(home, host_id).await?;
        let (stored, repo_key) = self
            .roster
            .put_worktree_launch_script(&self.caller, &home.session_id, host_id, repo, name, body)
            .await
            .map_err(|error| error.to_string())?;
        Ok(json!({
            "host_id": host_id,
            "repo_key": repo_key,
            "script": script_json(&stored),
        }))
    }

    async fn get_host_worktree_launch_scripts(
        &self,
        home: &HomeCaller,
        host_id: &str,
        repo: &str,
    ) -> Result<Value, String> {
        self.on_roster(home, host_id).await?;
        let set = self
            .roster
            .worktree_launch_script_set(&self.caller, &home.session_id, host_id, repo)
            .await
            .map_err(|error| error.to_string())?;
        Ok(json!({
            "host_id": set.host_id,
            "repo_key": set.repo_key,
            "scripts": set.scripts.iter().map(script_json).collect::<Vec<_>>(),
        }))
    }
}

/// One cached launch script as the tools answer it.
fn script_json(script: &HostLaunchScript) -> Value {
    json!({
        "name": script.name,
        "body": script.body,
        "sha256": script.sha256,
        "updated_unix_ms": script.updated_unix_ms,
        "installed_sha256": script.installed_sha256,
        "installed": script.is_installed(),
    })
}

/// A roster kind as the tools answer it, like [`entry_json`].
fn kind_json(kind: RosterHostKind) -> Value {
    match kind {
        RosterHostKind::Daemon => json!("daemon"),
        RosterHostKind::Ssh => json!("ssh"),
        RosterHostKind::Coder => json!("coder"),
        RosterHostKind::Vm => json!("vm"),
    }
}

impl super::ExecToolRpcHandler {
    /// Serve `req`'s host tool for its project-home caller over the attached roster and lifecycles.
    pub(super) async fn run_host_tool(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &std::path::Path,
    ) -> Result<ExecuteToolResponse, Status> {
        let sources = self.host_tools()?;
        let (home, _role) = super::task_tools::task_tool_caller(
            &self.fs,
            sessions_base,
            &req.session_id,
            &req.tool_name,
        )?;
        // The roster caller, the way `HostServiceImpl::roster_caller` builds one: the signed-in
        // person and the OS user their sessions run as. A call carrying no session, or one whose
        // person maps to no OS user here, has no roster to answer.
        let subject = (self.user_resolver)(&req.session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
        let os_user = self
            .config
            .os_user_for_github(&subject)
            .ok_or_else(|| Status::permission_denied("user not mapped to OS user"))?;
        let tools = sources.tools_for(RosterCaller { subject, os_user });
        let outcome = execute_host_tool(&tools, &home, &req.tool_name, &req.args_json).await;
        Ok(ExecuteToolResponse {
            result_json: outcome.result_json,
            is_error: outcome.is_error,
            error_message: outcome.error_message,
            job_id: outcome.job_id,
            job_running: outcome.job_running,
        })
    }
}
