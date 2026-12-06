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

use crate::gate::Admitted;
use crate::refusal::Refusal;
use crate::AppDebug;

/// How long the operator has to click Run.
pub const APPROVAL_DEADLINE: Duration = Duration::from_secs(60);
/// How long an approved script has to settle.
pub const RUN_DEADLINE: Duration = Duration::from_secs(10);
/// The largest result a window may answer, in bytes of JSON.
pub const RESULT_CAP_BYTES: usize = 64 * 1024;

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
pub async fn run_eval(
    tools: &AppDebug,
    admitted: &Admitted,
    call: EvalCall,
) -> Result<Result<String, String>, Refusal> {
    let _ = (tools, admitted, call);
    // TODO(eval-browser): implement
    unimplemented!("TODO(eval-browser): implement run_eval")
}
