//! The `AppDebugEval` tool served on the exec-tool handler (`#app-debug` n3).
//!
//! Its own module, beside [`crate::exec_tool::app_debug`]'s log tools: the eval's serving is its
//! own shape — the approval phase refuses with a class, and the exec-tool surface returns that
//! class as the RPC's own status, the way the gate's refusals already do — while a log tool is
//! answered through the port's bare-reason surface.

use tddy_app_debug_api::api::admission::Admitted;
use tddy_app_debug_api::api::tools::AppDebugTools;
use tddy_app_debug_api::api::window::EvalCall;
use tddy_rpc::Status;
use tddy_service_interface::proto::exec_tools::ExecuteToolResponse;
use tddy_tool_engine_session_tools::app_debug_tools::APP_DEBUG_EVAL;

/// The script an eval carries: a string argument, whatever its length — the length cap is the
/// eval's own refusal (`run_eval`), not a malformed call.
pub(super) fn a_script_reason(args: &serde_json::Value) -> Result<String, String> {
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
pub(super) async fn run_the_eval(
    tools: &dyn AppDebugTools,
    admitted: &Admitted,
    window_id: String,
    script: String,
) -> Result<ExecuteToolResponse, Status> {
    let session_name = tools
        .session_name(admitted)
        .unwrap_or_else(|| admitted.grant.session_id.clone());
    let call = EvalCall {
        window_id,
        script,
        session_name,
    };
    match tools.run_eval(admitted, call).await {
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
