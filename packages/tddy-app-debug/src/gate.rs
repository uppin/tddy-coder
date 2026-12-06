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

use crate::audit::{sha256_hex, AuditOutcome, AuditRecord};
use crate::caller::Caller;
use crate::grants::Grant;
use crate::refusal::{Refusal, RefusalCode};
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
        let tools = self.tools;
        let settings = tools.settings().current();
        // 1. The tools are effectively on.
        if !settings.enabled
            || tools
                .eligibility()
                .eligible_projects(&settings.project_urls)
                .is_empty()
        {
            return false;
        }
        // 2. The operator granted this session since the daemon started.
        let Some(grant) = tools.grants().get(session_id) else {
            return false;
        };
        // 3. The grant's project is eligible now.
        if !tools
            .eligibility()
            .is_eligible(&settings.project_urls, &grant.project_id)
        {
            return false;
        }
        // 4. The caller is bound to the session.
        let Some(caller) = tools.callers().resolve(session_token).await else {
            return false;
        };
        match caller.principal {
            crate::caller::Principal::Agent {
                session_id: agent_session,
            } => agent_session == session_id,
            crate::caller::Principal::User => tools
                .sessions()
                .session(&caller.os_user, session_id)
                .is_some(),
        }
    }

    /// Decide `call`: conditions 1–7. Writes the `requested` record first (refusing when it cannot),
    /// and a `refused` record with the reason when any condition fails.
    pub async fn decide(&self, call: &ToolCall) -> Result<Admitted, Refusal> {
        let tools = self.tools;
        // The caller is resolved before anything is written: the records name who held the token.
        let caller = match tools.callers().resolve(&call.session_token).await {
            Some(caller) => caller,
            None => {
                let refusal = Refusal::new(
                    RefusalCode::PermissionDenied,
                    "the session token does not resolve to a caller this daemon knows",
                );
                let mut record =
                    AuditRecord::base(crate::audit::mint_audit_id(), AuditOutcome::Refused, "", "");
                self.fill_call_details(&mut record, call);
                record.reason = refusal.reason.clone();
                if let Err(e) = tools.audit().append(&record) {
                    log::error!(
                        "the app debug audit trail could not record the refusal ({}); the refusal \
                         returned to the caller is: {}",
                        e.reason,
                        refusal.reason
                    );
                }
                return Err(refusal);
            }
        };
        // 7. The `requested` record is written before anything is dispatched.
        let audit_id = crate::audit::mint_audit_id();
        let mut requested = AuditRecord::base(
            audit_id.clone(),
            AuditOutcome::Requested,
            caller.principal_as_str(),
            &caller.login,
        );
        self.fill_call_details(&mut requested, call);
        tools.audit().append(&requested)?;

        match self.check_conditions(call, &caller).await {
            Ok(grant) => Ok(Admitted {
                caller,
                grant,
                audit_id,
            }),
            Err(refusal) => {
                let mut refused = AuditRecord::base(
                    audit_id,
                    AuditOutcome::Refused,
                    caller.principal_as_str(),
                    &caller.login,
                );
                self.fill_call_details(&mut refused, call);
                refused.reason = refusal.reason.clone();
                if let Err(e) = tools.audit().append(&refused) {
                    log::error!(
                        "the app debug audit trail could not record the refusal ({}); the refusal \
                         returned to the caller is: {}",
                        e.reason,
                        refusal.reason
                    );
                }
                Err(refusal)
            }
        }
    }

    /// Record how an admitted call ended, with its result's size and hash.
    pub fn finish(
        &self,
        admitted: &Admitted,
        outcome: AuditOutcome,
        result_json: &str,
    ) -> Result<(), Refusal> {
        let mut record = AuditRecord::base(
            admitted.audit_id.clone(),
            outcome,
            admitted.caller.principal_as_str(),
            &admitted.caller.login,
        );
        record.session_id = admitted.grant.session_id.clone();
        record.project_id = admitted.grant.project_id.clone();
        record.result_bytes = result_json.len() as u64;
        record.result_sha256 = sha256_hex(result_json);
        self.tools.audit().append(&record)
    }

    /// The windows an admitted call may see: the session owner's own, attached directly here.
    #[must_use]
    pub fn windows_for(&self, admitted: &Admitted) -> Vec<WindowInfo> {
        self.tools.windows().windows_of(&admitted.caller.os_user)
    }

    /// The tool's identity on the record: which session, which tool, which window, and the
    /// arguments as sent with their digest.
    fn fill_call_details(&self, record: &mut AuditRecord, call: &ToolCall) {
        record.session_id = call.session_id.clone();
        record.tool = call.tool.clone();
        record.window_id = call.window_id.clone().unwrap_or_default();
        record.args_json = call.args_json.clone();
        record.args_sha256 = sha256_hex(&call.args_json);
        if let Some(window) = call
            .window_id
            .as_deref()
            .and_then(|id| self.tools.windows().get(id))
        {
            record.target = window.target.as_audit_str().to_string();
        }
    }

    /// Conditions 1–6 of the gate; condition 7 (the audit write) is `decide`'s own step.
    async fn check_conditions(&self, call: &ToolCall, caller: &Caller) -> Result<Grant, Refusal> {
        let tools = self.tools;
        let settings = tools.settings().current();
        // 1. Effective on: stored switch AND an eligible project.
        if !settings.enabled {
            return Err(Refusal::new(
                RefusalCode::FailedPrecondition,
                "the app debug tools are switched off in Settings",
            ));
        }
        if tools
            .eligibility()
            .eligible_projects(&settings.project_urls)
            .is_empty()
        {
            return Err(Refusal::new(
                RefusalCode::FailedPrecondition,
                "no project of this daemon matches the URL list, so the app debug tools are \
                 effectively off",
            ));
        }
        // 2. The operator granted this session since the daemon started.
        let Some(grant) = tools.grants().get(&call.session_id) else {
            return Err(Refusal::new(
                RefusalCode::PermissionDenied,
                format!(
                    "the operator has not granted session {} since this daemon started",
                    call.session_id
                ),
            ));
        };
        // 3. The grant's project is eligible now — never the session file's own claim.
        if !tools
            .eligibility()
            .is_eligible(&settings.project_urls, &grant.project_id)
        {
            return Err(Refusal::new(
                RefusalCode::FailedPrecondition,
                format!(
                    "the granted project {} is no longer a local, live project on the URL list",
                    grant.project_id
                ),
            ));
        }
        // 4. The caller is bound to the session: an agent token minted for it, or a user whose OS
        // user holds the session.
        match &caller.principal {
            crate::caller::Principal::Agent { session_id } if session_id == &call.session_id => {}
            crate::caller::Principal::Agent { session_id } => {
                return Err(Refusal::new(
                    RefusalCode::PermissionDenied,
                    format!(
                        "this agent token was minted for session {session_id}, not for {}",
                        call.session_id
                    ),
                ));
            }
            crate::caller::Principal::User => {
                if tools
                    .sessions()
                    .session(&caller.os_user, &call.session_id)
                    .is_none()
                {
                    return Err(Refusal::new(
                        RefusalCode::PermissionDenied,
                        format!(
                            "the caller's OS user {} does not hold session {}",
                            caller.os_user, call.session_id
                        ),
                    ));
                }
            }
        }
        // 5. The call is served here, not forwarded to or from a peer daemon.
        if !call.daemon_instance_id.is_empty()
            && call.daemon_instance_id != call.local_daemon_instance_id
        {
            return Err(Refusal::new(
                RefusalCode::FailedPrecondition,
                format!(
                    "the call is addressed to peer daemon {} and the app debug tools are never \
                     forwarded to or from a peer — they are served only by the daemon a window is \
                     attached to",
                    call.daemon_instance_id
                ),
            ));
        }
        // 6. The named window, when one is named, belongs to the session's OS user.
        if let Some(window_id) = &call.window_id {
            match tools.windows().get(window_id) {
                None => {
                    return Err(Refusal::new(
                        RefusalCode::NotFound,
                        format!("no window {window_id} is attached to this daemon"),
                    ));
                }
                Some(window) if window.owner_os_user != caller.os_user => {
                    return Err(Refusal::new(
                        RefusalCode::PermissionDenied,
                        format!(
                            "window {window_id} belongs to another OS user's dashboard, not to {}",
                            caller.os_user
                        ),
                    ));
                }
                Some(_) => {}
            }
        }
        Ok(grant)
    }
}
