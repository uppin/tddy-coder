//! The `AppDebug*` tools served through the exec-tool handler (`#app-debug` n1).
//!
//! The gate (`tddy-app-debug`) is the one decision for both offering and serving; this module is
//! the seam between it and family L: the offered-catalog widening asks [`AppDebugPort::offers`],
//! and a call runs through [`AppDebugPort::call`] once the gate has admitted it.
//!
//! The gate's decision is taken **here**, ahead of the port, because the exec-tool surface
//! returns a refusal as the RPC's own status with the class the gate gave it —
//! `permission_denied` for a session the operator did not grant, `failed_precondition` for the
//! tools being off or a call addressed at a peer — while the port's refusal is a bare reason
//! that cannot carry that class. Deciding twice would write the call's `requested` audit record
//! twice, so the port answers an **admitted** call: [`AppDebugPort::call`] on
//! [`ServedAppDebug`] records the outcome under the admission's audit id and never re-decides.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_app_debug::{Admitted, AppDebug, AuditOutcome, Target, WindowInfo};
use tddy_daemon_kernel::daemon_identity::{
    local_base_instance_id_for_config, local_instance_id_for_config,
};
use tddy_rpc::Status;
use tddy_service::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_tool_engine::app_debug_tools::{
    execute_app_debug_tool, is_app_debug_tool, AppDebugCall, AppDebugPort,
};

use super::ExecToolRpcHandler;

impl ExecToolRpcHandler {
    /// Serve `req`'s app debug tool on this daemon (`#app-debug` n1).
    ///
    /// The gate decides once, here, so its refusal reaches the caller as the RPC's own status
    /// with the class the gate gave it. The admitted call is then answered through the port.
    pub(super) async fn run_app_debug_tool(
        &self,
        req: &ExecuteToolRequest,
    ) -> Result<ExecuteToolResponse, Status> {
        let tools = self.attached_app_debug(&req.tool_name)?;
        let admitted = tools
            .gate()
            .decide(&self.app_debug_tool_call(req))
            .await
            .map_err(Status::from)?;
        let port = ServedAppDebug { tools, admitted };
        let outcome = execute_app_debug_tool(&port, &the_app_debug_call(req)).await;
        Ok(ExecuteToolResponse {
            result_json: outcome.result_json,
            is_error: outcome.is_error,
            error_message: outcome.error_message,
            job_id: outcome.job_id,
            job_running: outcome.job_running,
        })
    }

    /// Refuse, before any peer forward, an app debug tool call addressed at another daemon.
    ///
    /// The gate decides — it refuses and audits the call, naming the peer forward it will never
    /// make — so the refusal reaches the caller with the class the gate gave it and the audit
    /// record already written. A call addressed here, or naming no daemon at all, falls through
    /// to the ordinary dispatch. The handler itself never forwards one of these calls: even a
    /// call the gate admitted is refused here rather than sent on.
    pub(super) async fn refuse_a_peer_addressed_app_debug_call(
        &self,
        req: &ExecuteToolRequest,
    ) -> Result<(), Status> {
        if !is_app_debug_tool(&req.tool_name) {
            return Ok(());
        }
        if !self.addresses_another_daemon(&req.daemon_instance_id) {
            return Ok(());
        }
        let tools = self.attached_app_debug(&req.tool_name)?;
        match tools.gate().decide(&self.app_debug_tool_call(req)).await {
            Err(refusal) => Err(Status::from(refusal)),
            // The gate admitted a call this daemon may not serve on a peer's behalf; the refusal
            // is this handler's own, and the gate's admission is discarded unused.
            Ok(_) => Err(Status::failed_precondition(
                "an app debug tool call addressed at another daemon is never forwarded to a peer",
            )),
        }
    }

    /// The attached app debug tools, or a refusal naming the missing wiring: a composition root
    /// that attached none offers nothing and serves nothing — there is no bare gate to fall back
    /// to, because one built here would decide over a different switch, grant store and audit
    /// trail than the settings service and `AppDebugService` share.
    fn attached_app_debug(&self, tool_name: &str) -> Result<Arc<AppDebug>, Status> {
        self.project_home_host
            .app_debug
            .get()
            .cloned()
            .ok_or_else(|| {
                Status::failed_precondition(format!(
                    "tool {tool_name} is refused: this daemon's app debug tools were never \
                 attached to its exec-tool handler"
                ))
            })
    }

    /// The gate's view of `req`: one call, addressed as the request addresses it, and named as
    /// this handler's daemon addresses itself.
    fn app_debug_tool_call(&self, req: &ExecuteToolRequest) -> tddy_app_debug::ToolCall {
        tddy_app_debug::ToolCall {
            session_token: req.session_token.clone(),
            session_id: req.session_id.clone(),
            tool: req.tool_name.clone(),
            args_json: req.args_json.clone(),
            daemon_instance_id: req.daemon_instance_id.clone(),
            local_daemon_instance_id: local_instance_id_for_config(&self.config),
            window_id: None,
        }
    }

    /// Whether `daemon_instance_id` names a daemon other than this one — by either of the two ids
    /// a caller may address this daemon under, the run's routing id or the durable one its roster
    /// rows carry.
    fn addresses_another_daemon(&self, daemon_instance_id: &str) -> bool {
        let addressed = daemon_instance_id.trim();
        !addressed.is_empty()
            && addressed != local_instance_id_for_config(&self.config)
            && addressed != local_base_instance_id_for_config(&self.config)
    }
}

/// The daemon's app debug tools, serving one call the gate has already admitted.
struct ServedAppDebug {
    tools: Arc<AppDebug>,
    admitted: Admitted,
}

#[async_trait]
impl AppDebugPort for ServedAppDebug {
    async fn offers(&self, session_token: &str, session_id: &str) -> bool {
        self.tools.gate().offers(session_token, session_id).await
    }

    async fn call(&self, _call: &AppDebugCall) -> Result<String, String> {
        // The gate decided before the port was handed the call; this is the answering half of
        // [`AppDebugPort`], recording the outcome under the admission's own audit id.
        let windows = self.tools.gate().windows_for(&self.admitted);
        let result = the_windows_answer(&windows);
        self.tools
            .gate()
            .finish(&self.admitted, AuditOutcome::Completed, &result)
            .map_err(|refusal| refusal.reason)?;
        Ok(result)
    }
}

/// The call as the port receives it.
fn the_app_debug_call(req: &ExecuteToolRequest) -> AppDebugCall {
    AppDebugCall {
        session_token: req.session_token.clone(),
        session_id: req.session_id.clone(),
        tool_name: req.tool_name.clone(),
        args_json: req.args_json.clone(),
        daemon_instance_id: req.daemon_instance_id.clone(),
    }
}

/// `AppDebugListWindows`' answer: the windows the admitted call may see.
fn the_windows_answer(windows: &[WindowInfo]) -> String {
    serde_json::json!({
        "windows": windows
            .iter()
            .map(|window| serde_json::json!({
                "window_id": window.window_id,
                "owner_login": window.owner_login,
                "owner_os_user": window.owner_os_user,
                "target": match window.target {
                    Target::Browser => "browser",
                    Target::Desktop => "desktop",
                },
                "user_agent": window.page.user_agent,
                "page_path": window.page.page_path,
                "capabilities": window.page.capabilities,
                "attached_at_unix_ms": window.attached_at_unix_ms,
            }))
            .collect::<Vec<_>>(),
    })
    .to_string()
}
