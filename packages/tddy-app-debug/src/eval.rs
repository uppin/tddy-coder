//! Script evaluation in a dashboard window, approved per call by the operator in that window
//! (`#app-debug` n3, decision D2; threat T7).
//!
//! An eval is two requests on n2's path, each single-use: `ApproveEval` (the operator's Run or Deny,
//! [`APPROVAL_DEADLINE`]; no answer is a denial), then — only when approved — `RunApprovedEval`
//! ([`RUN_DEADLINE`]), answered with the settled value. One eval may wait for approval per window.
//! The full script and its SHA-256 are written to the audit trail before the prompt is shown.
//!
//! Feature doc: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-eval-browser.md.

use std::time::Duration;

use tddy_service::proto::app_debug::{
    answer_request_request::Answer, eval_result::Outcome, window_request::Body, ApproveEval,
    EvalApproval, EvalResult, RunApprovedEval, WindowRequest,
};

use crate::audit::AuditOutcome;
use crate::gate::Admitted;
use crate::refusal::{Refusal, RefusalCode};
use crate::AppDebug;

/// How long the operator has to click Run.
pub const APPROVAL_DEADLINE: Duration = Duration::from_secs(60);
/// How long an approved script has to settle.
pub const RUN_DEADLINE: Duration = Duration::from_secs(10);
/// The largest result a window may answer, in bytes of JSON.
pub const RESULT_CAP_BYTES: usize = 64 * 1024;
/// The largest script an eval may carry, in bytes — what the tool schema types as `maxLength`.
pub const SCRIPT_CAP_BYTES: usize = 16 * 1024;

/// One eval an admitted call asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvalCall {
    pub window_id: String,
    pub script: String,
    /// Shown in the prompt.
    pub session_name: String,
}

/// Ask the operator in the window, then run the script there. `Ok` carries the settled value as
/// JSON; a thrown or rejected script is `Err` with its message. A denial, a timeout, a framed
/// window or a second eval waiting on the same window is a refusal, audited.
///
/// The gate has already admitted the call and written its `requested` record — this function
/// never re-decides. Every refusal it produces itself is audited under the admission's audit id;
/// the pump audits its own.
pub async fn run_eval(
    tools: &AppDebug,
    admitted: &Admitted,
    call: EvalCall,
) -> Result<Result<String, String>, Refusal> {
    if call.script.len() > SCRIPT_CAP_BYTES {
        let reason = format!(
            "the script is {} bytes, over the {SCRIPT_CAP_BYTES}-byte cap an eval may carry",
            call.script.len()
        );
        return Err(audited_refusal(
            tools,
            admitted,
            AuditOutcome::Refused,
            RefusalCode::FailedPrecondition,
            reason,
        ));
    }

    // Phase 1 — the operator's decision. The request's id is minted by the pump; the run phase
    // names it, so the approval is bound to the one run it approved.
    let approve_request = WindowRequest {
        request_id: String::new(),
        body: Some(Body::ApproveEval(ApproveEval {
            script: call.script.clone(),
            session_id: admitted.grant.session_id.clone(),
            session_name: call.session_name.clone(),
            project_id: admitted.grant.project_id.clone(),
            principal: admitted.caller.principal_as_str().to_string(),
        })),
    };
    let (approve_request, answer) =
        send(tools, admitted, &call, approve_request, APPROVAL_DEADLINE).await?;
    match answer {
        Answer::EvalApproval(EvalApproval { approved: true }) => {}
        Answer::EvalApproval(EvalApproval { approved: false }) => {
            let reason = format!("the operator denied the eval in window {}", call.window_id);
            return Err(audited_refusal(
                tools,
                admitted,
                AuditOutcome::Denied,
                RefusalCode::PermissionDenied,
                reason,
            ));
        }
        other => {
            let reason = format!(
                "window {} answered something other than an approval decision: {}",
                call.window_id,
                the_answer_kind(&other)
            );
            return Err(audited_refusal(
                tools,
                admitted,
                AuditOutcome::Refused,
                RefusalCode::FailedPrecondition,
                reason,
            ));
        }
    }

    // Phase 2 — only an approved eval runs, and only the script the approval carried: the run
    // names the approval's request id, and the page holds the script itself.
    let run_request = WindowRequest {
        request_id: String::new(),
        body: Some(Body::RunApprovedEval(RunApprovedEval {
            approval_request_id: approve_request.request_id,
        })),
    };
    let (_run_request, answer) = send(tools, admitted, &call, run_request, RUN_DEADLINE).await?;
    match answer {
        Answer::EvalResult(EvalResult {
            outcome: Some(Outcome::ValueJson(json)),
        }) => {
            if json.len() > RESULT_CAP_BYTES {
                let reason = format!(
                    "window {} answered a result of {} bytes, over the {RESULT_CAP_BYTES}-byte \
                     cap an eval may return",
                    call.window_id,
                    json.len()
                );
                return Err(audited_refusal(
                    tools,
                    admitted,
                    AuditOutcome::Refused,
                    RefusalCode::FailedPrecondition,
                    reason,
                ));
            }
            tools
                .gate()
                .finish(admitted, AuditOutcome::Completed, &json)?;
            Ok(Ok(json))
        }
        Answer::EvalResult(EvalResult {
            outcome: Some(Outcome::Error(message)),
        }) => {
            // The script settled to an error: the eval ran, and its outcome is the script's, not a
            // refusal of the eval.
            tools
                .gate()
                .finish(admitted, AuditOutcome::Failed, &message)?;
            Ok(Err(message))
        }
        Answer::EvalResult(EvalResult { outcome: None }) => {
            let reason = format!(
                "window {} answered an eval result that carries no outcome",
                call.window_id
            );
            Err(audited_refusal(
                tools,
                admitted,
                AuditOutcome::Refused,
                RefusalCode::FailedPrecondition,
                reason,
            ))
        }
        Answer::Error(reason) => Err(audited_refusal(
            tools,
            admitted,
            AuditOutcome::Refused,
            RefusalCode::FailedPrecondition,
            reason,
        )),
        other => {
            let reason = format!(
                "window {} answered something other than an eval result: {}",
                call.window_id,
                the_answer_kind(&other)
            );
            Err(audited_refusal(
                tools,
                admitted,
                AuditOutcome::Refused,
                RefusalCode::FailedPrecondition,
                reason,
            ))
        }
    }
}

/// Send `request` to the eval's window under `deadline`, returning the request the pump minted an
/// id for alongside the page's answer. The pump audits every refusal it produces itself, so a
/// failed send is returned bare.
async fn send(
    tools: &AppDebug,
    admitted: &Admitted,
    call: &EvalCall,
    request: WindowRequest,
    deadline: Duration,
) -> Result<(WindowRequest, Answer), Refusal> {
    let outgoing = crate::pump::Outgoing {
        audit_id: admitted.audit_id.clone(),
        session_id: admitted.grant.session_id.clone(),
        window_id: call.window_id.clone(),
        request: request.clone(),
    };
    let answer = tools.pump().send_with_deadline(outgoing, deadline).await?;
    Ok((request, answer))
}

/// Record `outcome` with `reason` under the admission's audit id, then the refusal of `code` — or,
/// when the trail cannot record it, the audit write's own refusal instead.
fn audited_refusal(
    tools: &AppDebug,
    admitted: &Admitted,
    outcome: AuditOutcome,
    code: RefusalCode,
    reason: String,
) -> Refusal {
    if let Err(write) = tools.gate().finish(admitted, outcome, &reason) {
        return write;
    }
    Refusal::new(code, reason)
}

/// What kind of answer `answer` is, for a refusal naming the mismatch.
fn the_answer_kind(answer: &Answer) -> &'static str {
    match answer {
        Answer::LogLines(_) => "log lines",
        Answer::LogLevel(_) => "a log level",
        Answer::EvalApproval(_) => "an approval decision",
        Answer::EvalResult(_) => "an eval result",
        Answer::StateReaders(_) => "a state-reader list",
        Answer::StateValue(_) => "a state value",
        Answer::DomMatches(_) => "DOM matches",
        Answer::Error(_) => "an error",
    }
}
