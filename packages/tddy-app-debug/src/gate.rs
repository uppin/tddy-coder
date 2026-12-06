//! The one decision every `AppDebug*` tool passes — used both to **offer** the tools to a session
//! and to **serve** a call, so the two can never disagree.
//!
//! A call is admitted only when every condition holds, and any unreadable input means no
//! (PRD § Gate, conditions 1–7; the eval approval, condition 8, is n3's):
//!
//! 1. the tools are effectively on (stored switch AND an eligible project);
//! 2. the operator granted this session since the daemon started;
//! 3. the grant's project is eligible now;
//! 4. the caller is bound to the session — an agent token minted for this session, or the
//!    operator's own token for a session of their OS user;
//! 5. the call is served here — not forwarded to or from a peer daemon;
//! 6. the target window, when one is named, belongs to the session's OS user;
//! 7. the `requested` audit record was written.
//!
//! A refusal is audited with its reason before it is returned.

use crate::audit::AuditOutcome;
use crate::caller::Caller;
use crate::grants::Grant;
use crate::refusal::Refusal;
use crate::windows::WindowInfo;
use crate::AppDebug;

/// One tool call as the gate sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCall {
    pub session_token: String,
    pub session_id: String,
    pub tool: String,
    pub args_json: String,
    /// The `daemon_instance_id` the call names; empty or this daemon's own id means "here".
    pub daemon_instance_id: String,
    /// This daemon's own instance id, to compare `daemon_instance_id` against.
    pub local_daemon_instance_id: String,
    /// The window the call addresses, when it addresses one.
    pub window_id: Option<String>,
}

/// An admitted call: who made it, under which grant, and the audit id its outcome is recorded
/// under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admitted {
    pub caller: Caller,
    pub grant: Grant,
    pub audit_id: String,
}

/// The gate over one [`AppDebug`] instance.
pub struct AppDebugGate<'a> {
    tools: &'a AppDebug,
}

impl<'a> AppDebugGate<'a> {
    #[must_use]
    pub fn new(tools: &'a AppDebug) -> Self {
        Self { tools }
    }

    /// Whether the tools are offered to `session_id` for the holder of `session_token`: conditions
    /// 1–4. Nothing is audited — listing is not a call.
    pub async fn offers(&self, session_token: &str, session_id: &str) -> bool {
        let _ = (self.tools, session_token, session_id);
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement AppDebugGate::offers")
    }

    /// Decide `call`: conditions 1–7. Writes the `requested` record first (refusing when it cannot),
    /// and a `refused` record with the reason when any condition fails.
    pub async fn decide(&self, call: &ToolCall) -> Result<Admitted, Refusal> {
        let _ = call;
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement AppDebugGate::decide")
    }

    /// Record how an admitted call ended, with its result's size and hash.
    pub fn finish(
        &self,
        admitted: &Admitted,
        outcome: AuditOutcome,
        result_json: &str,
    ) -> Result<(), Refusal> {
        let _ = (admitted, outcome, result_json);
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement AppDebugGate::finish")
    }

    /// The windows an admitted call may see: the session owner's own, attached directly here.
    #[must_use]
    pub fn windows_for(&self, admitted: &Admitted) -> Vec<WindowInfo> {
        let _ = admitted;
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement AppDebugGate::windows_for")
    }
}
