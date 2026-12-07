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
use tddy_app_debug::{run_eval, Admitted, AppDebug, AuditOutcome, EvalCall, Outgoing, WindowInfo};
use tddy_daemon_kernel::daemon_identity::{
    local_base_instance_id_for_config, local_instance_id_for_config,
};
use tddy_rpc::Status;
use tddy_service::proto::app_debug::{
    answer_request_request::Answer, set_log_level, window_request::Body, GetLogLevel, ReadLogs,
    SetLogLevel, WindowRequest,
};
use tddy_service::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_tool_engine::app_debug_tools::{
    execute_app_debug_tool, is_app_debug_tool, AppDebugCall, AppDebugPort, APP_DEBUG_EVAL,
    APP_DEBUG_GET_LOG_LEVEL, APP_DEBUG_LIST_WINDOWS, APP_DEBUG_READ_LOGS, APP_DEBUG_SET_LOG_LEVEL,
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
        let mut gate_call = self.app_debug_tool_call(req);
        // The call names the window it asks, so the gate can weigh condition 6 — the window
        // belongs to the session's OS user — before anything is dispatched.
        let args = if names_a_window(&req.tool_name) {
            Some(
                serde_json::from_str::<serde_json::Value>(&req.args_json).map_err(|e| {
                    Status::invalid_argument(format!(
                        "tool {} needs a JSON object naming the window it asks: {e}",
                        req.tool_name
                    ))
                })?,
            )
        } else {
            None
        };
        if let Some(args) = &args {
            gate_call.window_id = Some(the_window_id(&req.tool_name, args)?);
        }
        let admitted = tools
            .gate()
            .decide(&gate_call)
            .await
            .map_err(Status::from)?;
        if req.tool_name == APP_DEBUG_SET_LOG_LEVEL {
            // A missing or non-string mask is the same class of malformed call as a missing
            // window_id, so it is refused here, before the port, as the RPC's own status.
            let refused = a_mask_or_reset_reason(&req.args_json)
                .and_then(|()| foreign_mask_reason(&req.args_json))
                .err();
            if let Some(reason) = refused {
                if let Err(e) = tools
                    .gate()
                    .finish(&admitted, AuditOutcome::Refused, &reason)
                {
                    log::error!(
                        "the app debug audit trail could not record the refusal ({}); the refusal \
                         returned to the caller is: {reason}",
                        e.reason
                    );
                }
                return Err(Status::invalid_argument(reason));
            }
        }
        if req.tool_name == APP_DEBUG_EVAL {
            // The eval is served on the handler, not through the port: its approval phase refuses
            // with a class — `permission_denied` for a denial, `unavailable` for an unanswered
            // prompt — and the exec-tool surface returns that class as the RPC's own status, the
            // way the gate's refusals above already do.
            let args = args.expect("the eval names a window, so its arguments were parsed");
            let script = a_script_reason(&args).map_err(|reason| {
                if let Err(e) = tools
                    .gate()
                    .finish(&admitted, AuditOutcome::Refused, &reason)
                {
                    log::error!(
                        "the app debug audit trail could not record the refusal ({}); the refusal \
                         returned to the caller is: {reason}",
                        e.reason
                    );
                }
                Status::invalid_argument(reason)
            })?;
            return run_the_eval(
                &tools,
                &admitted,
                gate_call.window_id.expect("the eval names a window"),
                script,
            )
            .await;
        }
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

    async fn call(&self, call: &AppDebugCall) -> Result<String, String> {
        // The gate decided before the port was handed the call; this is the answering half of
        // [`AppDebugPort`], recording the outcome under the admission's own audit id.
        if call.tool_name == APP_DEBUG_LIST_WINDOWS {
            let windows = self.tools.gate().windows_for(&self.admitted);
            let result = the_windows_answer(&windows);
            self.tools
                .gate()
                .finish(&self.admitted, AuditOutcome::Completed, &result)
                .map_err(|refusal| refusal.reason)?;
            return Ok(result);
        }
        self.ask_the_window(call).await
    }
}

impl ServedAppDebug {
    /// Send a log tool's request to its window through the pump and turn the page's answer into the
    /// tool's result. The pump audits every refusal it produces itself, so a refusal of the pump's
    /// is returned bare; an answer is recorded under the admission's audit id.
    async fn ask_the_window(&self, call: &AppDebugCall) -> Result<String, String> {
        let args: serde_json::Value = serde_json::from_str(&call.args_json)
            .map_err(|e| format!("the arguments are not JSON the tool can read: {e}"))?;
        let Some(window_id) = args.get("window_id").and_then(serde_json::Value::as_str) else {
            return Err(format!(
                "tool {} carries no window_id to ask",
                call.tool_name
            ));
        };
        let outgoing = Outgoing {
            audit_id: self.admitted.audit_id.clone(),
            session_id: call.session_id.clone(),
            window_id: window_id.to_string(),
            request: the_window_request(call, &args)?,
        };
        match self.tools.pump().send(outgoing).await {
            Ok(Answer::LogLines(lines)) => {
                let result = serde_json::json!({
                    "lines": lines
                        .lines
                        .iter()
                        .map(|line| serde_json::json!({
                            "seq": line.seq,
                            "at_unix_ms": line.at_unix_ms,
                            "level": line.level,
                            "namespace": line.namespace,
                            "text": line.text,
                        }))
                        .collect::<Vec<_>>(),
                    "next_cursor": lines.next_cursor,
                })
                .to_string();
                self.tools
                    .gate()
                    .finish(&self.admitted, AuditOutcome::Completed, &result)
                    .map_err(|refusal| refusal.reason)?;
                Ok(result)
            }
            Ok(Answer::LogLevel(level)) => {
                let result = serde_json::json!({
                    "mask": level.mask,
                    "namespaces_seen": level.namespaces_seen,
                })
                .to_string();
                self.tools
                    .gate()
                    .finish(&self.admitted, AuditOutcome::Completed, &result)
                    .map_err(|refusal| refusal.reason)?;
                Ok(result)
            }
            Ok(Answer::Error(reason)) => {
                self.tools
                    .gate()
                    .finish(&self.admitted, AuditOutcome::Refused, &reason)
                    .map_err(|refusal| refusal.reason)?;
                Err(reason)
            }
            // A log question answered with an eval's answer is not this call's answer: the page
            // answered the wrong request, so the call is refused, audited, rather than misread.
            Ok(answer @ (Answer::EvalApproval(_) | Answer::EvalResult(_))) => {
                let reason = format!(
                    "tool {} was answered with {}, not the log answer it asked for",
                    call.tool_name,
                    match &answer {
                        Answer::EvalApproval(_) => "an approval decision",
                        Answer::EvalResult(_) => "an eval result",
                        _ => unreachable!("the arm matched only the two eval answers"),
                    }
                );
                self.tools
                    .gate()
                    .finish(&self.admitted, AuditOutcome::Refused, &reason)
                    .map_err(|refusal| refusal.reason)?;
                Err(reason)
            }
            // The pump wrote this refusal's record itself; a second one would audit it twice.
            Err(refusal) => Err(refusal.reason),
        }
    }
}

/// The `WindowRequest` a log tool's arguments ask for; the pump mints its `request_id`.
fn the_window_request(
    call: &AppDebugCall,
    args: &serde_json::Value,
) -> Result<WindowRequest, String> {
    let body = match call.tool_name.as_str() {
        APP_DEBUG_READ_LOGS => Body::ReadLogs(ReadLogs {
            cursor: an_optional_u64(args, "cursor")?.unwrap_or(0),
            limit: an_optional_u64(args, "limit")?.unwrap_or(0) as u32,
        }),
        APP_DEBUG_GET_LOG_LEVEL => Body::GetLogLevel(GetLogLevel {}),
        APP_DEBUG_SET_LOG_LEVEL => Body::SetLogLevel(SetLogLevel {
            change: Some(if resets_mask(args) {
                set_log_level::Change::Reset(true)
            } else {
                set_log_level::Change::Mask(
                    args.get("mask")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                )
            }),
        }),
        other => return Err(format!("tool {other} does not ask a window a log question")),
    };
    Ok(WindowRequest {
        request_id: String::new(),
        body: Some(body),
    })
}

/// An optional non-negative integer argument: `None` when the key is absent, and an error naming
/// the field when it is present but not a non-negative integer — the tool schema types it as an
/// integer, so the daemon enforces the type instead of coercing a wrong one to the default.
fn an_optional_u64(args: &serde_json::Value, field: &str) -> Result<Option<u64>, String> {
    match args.get(field) {
        None => Ok(None),
        Some(value) => value
            .as_u64()
            .map(Some)
            .ok_or_else(|| format!("{field} must be a non-negative integer, not {value}")),
    }
}

/// Whether a `SetLogLevel` call resets the mask to the configured one rather than setting one.
fn resets_mask(args: &serde_json::Value) -> bool {
    args.get("reset").and_then(serde_json::Value::as_bool) == Some(true)
}

/// The reason a `SetLogLevel` call carries no mask the tool can set, or `Ok` when it resets or
/// names one: `mask` must be a string — an empty one is allowed — unless the call resets with
/// `reset: true`. Refused before the port, as the same class of malformed call as a missing
/// `window_id`, so the caller sees the RPC's own `invalid_argument`.
fn a_mask_or_reset_reason(args_json: &str) -> Result<(), String> {
    let args: serde_json::Value = serde_json::from_str(args_json)
        .map_err(|e| format!("the arguments are not JSON the tool can read: {e}"))?;
    if resets_mask(&args) {
        return Ok(());
    }
    args.get("mask")
        .and_then(serde_json::Value::as_str)
        .map(|_| ())
        .ok_or_else(|| {
            format!("tool {APP_DEBUG_SET_LOG_LEVEL} needs mask (a string) or reset: true")
        })
}

/// The window a log tool's arguments name.
fn the_window_id(tool_name: &str, args: &serde_json::Value) -> Result<String, Status> {
    args.get("window_id")
        .and_then(serde_json::Value::as_str)
        .filter(|window_id| !window_id.is_empty())
        .map(str::to_string)
        .ok_or_else(|| {
            Status::invalid_argument(format!(
                "tool {tool_name} needs the window_id of a window from AppDebugListWindows"
            ))
        })
}

/// Whether `tool_name` is one of the three log tools, which name a window; `AppDebugListWindows`
/// names none.
fn is_a_log_tool(tool_name: &str) -> bool {
    matches!(
        tool_name,
        APP_DEBUG_READ_LOGS | APP_DEBUG_GET_LOG_LEVEL | APP_DEBUG_SET_LOG_LEVEL
    )
}

/// Whether `tool_name` addresses one window: the three log tools and `AppDebugEval` do;
/// `AppDebugListWindows` names none.
fn names_a_window(tool_name: &str) -> bool {
    is_a_log_tool(tool_name) || tool_name == APP_DEBUG_EVAL
}

/// The script an eval carries: a string argument, whatever its length — the length cap is the
/// eval's own refusal (`run_eval`), not a malformed call.
fn a_script_reason(args: &serde_json::Value) -> Result<String, String> {
    args.get("script")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| {
            format!("tool {APP_DEBUG_EVAL} needs script (a string) to evaluate in the window")
        })
}

/// Serve an admitted `AppDebugEval`: ask the operator in the window (`run_eval`), then answer the
/// tool with the settled value — or the refusal as the RPC's own status, with the class the
/// refusal carries. A script that settled to an error is the tool's error, not a refusal.
async fn run_the_eval(
    tools: &AppDebug,
    admitted: &Admitted,
    window_id: String,
    script: String,
) -> Result<ExecuteToolResponse, Status> {
    let session_name = tools
        .sessions()
        .session(&admitted.caller.os_user, &admitted.grant.session_id)
        .map(|facts| facts.name)
        .unwrap_or_else(|| admitted.grant.session_id.clone());
    let call = EvalCall {
        window_id,
        script,
        session_name,
    };
    match run_eval(tools, admitted, call).await {
        Ok(Ok(result_json)) => Ok(ExecuteToolResponse {
            result_json,
            is_error: false,
            error_message: String::new(),
            job_id: String::new(),
            job_running: false,
        }),
        Ok(Err(message)) => Ok(ExecuteToolResponse {
            result_json: String::new(),
            is_error: true,
            error_message: message,
            job_id: String::new(),
            job_running: false,
        }),
        Err(refusal) => Err(Status::from(refusal)),
    }
}

/// The reason a `SetLogLevel` call must be refused before it reaches a window, or `Ok` when it
/// resets or names only `tddy:*` namespaces. The page accepts `tddy:*` namespaces only, so the
/// daemon refuses a foreign one instead of spending a request on it; an empty mask is allowed.
fn foreign_mask_reason(args_json: &str) -> Result<(), String> {
    let args: serde_json::Value = serde_json::from_str(args_json)
        .map_err(|e| format!("the arguments are not JSON the tool can read: {e}"))?;
    if resets_mask(&args) {
        return Ok(());
    }
    let mask = args
        .get("mask")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let Some(foreign) = mask
        .split(',')
        .find(|namespace| !namespace.is_empty() && !namespace.starts_with("tddy:"))
    else {
        return Ok(());
    };
    Err(format!(
        "namespace {foreign} is outside tddy:*; a tool may set only tddy:* namespaces"
    ))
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
                "target": window.target.as_audit_str(),
                "user_agent": window.page.user_agent,
                "page_path": window.page.page_path,
                "capabilities": window.page.capabilities,
                "attached_at_unix_ms": window.attached_at_unix_ms,
            }))
            .collect::<Vec<_>>(),
    })
    .to_string()
}
