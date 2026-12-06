//! `app_debug.AppDebugService`: window attach, the operator's session grants, the audit listing.
//! Every method refuses a token carrying the agent principal.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_rpc::{Request, Response, Status};
use tddy_service::proto::app_debug::{
    AnswerRequestRequest, AnswerRequestResponse, AppDebugService, AttachWindowRequest,
    ListAuditEntriesRequest, ListAuditEntriesResponse, ListSessionGrantsRequest,
    ListSessionGrantsResponse, SessionGrant, SetSessionGrantRequest, SetSessionGrantResponse,
};

use crate::audit::{unix_ms_now, AuditOutcome, AuditRecord};
use crate::grants::Grant;
use crate::refusal::{Refusal, RefusalCode};
use crate::windows::{AttachedWindowStream, PageDescription, Target};
use crate::AppDebug;

/// How many audit entries `ListAuditEntries` returns when the caller names no limit.
const DEFAULT_AUDIT_LIMIT: usize = 100;

/// Serves `AppDebugService` over one daemon's [`AppDebug`].
#[derive(Clone)]
pub struct AppDebugServiceImpl {
    tools: Arc<AppDebug>,
}

impl AppDebugServiceImpl {
    #[must_use]
    pub fn new(tools: Arc<AppDebug>) -> Self {
        Self { tools }
    }

    /// Whether the tools are effectively on right now: stored switch AND an eligible project.
    fn effectively_on(&self) -> bool {
        let settings = self.tools.settings().current();
        settings.enabled
            && !self
                .tools
                .eligibility()
                .eligible_projects(&settings.project_urls)
                .is_empty()
    }

    /// Audit `refusal` with its reason, then turn it into the RPC status the caller sees. A trail
    /// that cannot record the refusal is reported, but the refusal itself stands.
    fn audited_refusal(&self, mut record: AuditRecord, refusal: Refusal) -> Status {
        record.reason = refusal.reason.clone();
        if let Err(e) = self.tools.audit().append(&record) {
            log::error!(
                "the app debug audit trail could not record the refusal ({}); the refusal \
                 returned to the caller is: {}",
                e.reason,
                refusal.reason
            );
        }
        refusal.into()
    }
}

#[async_trait]
impl AppDebugService for AppDebugServiceImpl {
    type AttachWindowStream = AttachedWindowStream;

    async fn attach_window(
        &self,
        request: Request<AttachWindowRequest>,
    ) -> Result<Response<Self::AttachWindowStream>, Status> {
        // The target is attested by the transport, so read it before anything the page sent.
        let transport = request.metadata().transport();
        let request = request.into_inner();
        let caller = match self.tools.callers().resolve(&request.session_token).await {
            Some(caller) => caller,
            None => {
                let mut record =
                    AuditRecord::base(crate::audit::mint_audit_id(), AuditOutcome::Refused, "", "");
                record.tool = "AttachWindow".to_string();
                let refusal = Refusal::new(
                    RefusalCode::PermissionDenied,
                    "the session token does not resolve to a caller this daemon knows",
                );
                return Err(self.audited_refusal(record, refusal));
            }
        };
        if caller.is_agent() {
            let mut record = AuditRecord::base(
                crate::audit::mint_audit_id(),
                AuditOutcome::Refused,
                caller.principal_as_str(),
                &caller.login,
            );
            record.tool = "AttachWindow".to_string();
            let refusal = Refusal::new(
                RefusalCode::PermissionDenied,
                "a session's agent cannot attach a window; only the operator's own signed-in page may",
            );
            return Err(self.audited_refusal(record, refusal));
        }
        if Target::attested_by(transport).is_none() {
            let mut record = AuditRecord::base(
                crate::audit::mint_audit_id(),
                AuditOutcome::Refused,
                caller.principal_as_str(),
                &caller.login,
            );
            record.tool = "AttachWindow".to_string();
            let refusal = Refusal::new(
                RefusalCode::FailedPrecondition,
                "this transport cannot attach a window; only the dashboard over HTTP or the desktop \
                 webview over its IPC bridge may",
            );
            return Err(self.audited_refusal(record, refusal));
        }
        let page = PageDescription {
            user_agent: request.user_agent.clone(),
            page_path: request.page_path.clone(),
            capabilities: request.capabilities.clone(),
        };
        match self
            .tools
            .windows()
            .attach(&caller, transport, page, self.effectively_on())
        {
            Ok((_, stream)) => Ok(Response::new(stream)),
            Err(refusal) => {
                let mut record = AuditRecord::base(
                    crate::audit::mint_audit_id(),
                    AuditOutcome::Refused,
                    caller.principal_as_str(),
                    &caller.login,
                );
                record.tool = "AttachWindow".to_string();
                Err(self.audited_refusal(record, refusal))
            }
        }
    }

    async fn set_session_grant(
        &self,
        request: Request<SetSessionGrantRequest>,
    ) -> Result<Response<SetSessionGrantResponse>, Status> {
        let request = request.into_inner();
        let caller = match self.tools.callers().resolve(&request.session_token).await {
            Some(caller) => caller,
            None => {
                let mut record =
                    AuditRecord::base(crate::audit::mint_audit_id(), AuditOutcome::Refused, "", "");
                record.tool = "SetSessionGrant".to_string();
                record.session_id = request.session_id.clone();
                let refusal = Refusal::new(
                    RefusalCode::PermissionDenied,
                    "the session token does not resolve to a caller this daemon knows",
                );
                return Err(self.audited_refusal(record, refusal));
            }
        };
        if caller.is_agent() {
            let mut record = AuditRecord::base(
                crate::audit::mint_audit_id(),
                AuditOutcome::Refused,
                caller.principal_as_str(),
                &caller.login,
            );
            record.session_id = request.session_id.clone();
            let refusal = Refusal::new(
                RefusalCode::PermissionDenied,
                "a session's agent cannot change its own debug tools grant; only the operator may",
            );
            return Err(self.audited_refusal(record, refusal));
        }
        let record = |phase| {
            let mut record = AuditRecord::base(
                crate::audit::mint_audit_id(),
                phase,
                caller.principal_as_str(),
                &caller.login,
            );
            record.session_id = request.session_id.clone();
            record
        };
        if request.enabled {
            let Some(facts) = self
                .tools
                .sessions()
                .session(&caller.os_user, &request.session_id)
            else {
                let refusal = Refusal::new(
                    RefusalCode::NotFound,
                    format!(
                        "session {} of OS user {} does not exist on this daemon",
                        request.session_id, caller.os_user
                    ),
                );
                return Err(self.audited_refusal(record(AuditOutcome::Refused), refusal));
            };
            if facts.orchestrator {
                let refusal = Refusal::new(
                    RefusalCode::PermissionDenied,
                    "orchestrator and project-home sessions get no debug tools switch",
                );
                return Err(self.audited_refusal(record(AuditOutcome::Refused), refusal));
            }
            let grant = Grant {
                session_id: request.session_id.clone(),
                project_id: facts.project_id.clone(),
                granted_by: caller.login.clone(),
                granted_at_unix_ms: unix_ms_now(),
            };
            self.tools.grants().grant(grant.clone());
            let mut audited = record(AuditOutcome::Grant);
            audited.project_id = grant.project_id.clone();
            if let Err(e) = self.tools.audit().append(&audited) {
                return Err(e.into());
            }
            return Ok(Response::new(SetSessionGrantResponse {
                grant: Some(SessionGrant {
                    session_id: grant.session_id,
                    project_id: grant.project_id,
                    granted_by: grant.granted_by,
                    granted_at_unix_ms: grant.granted_at_unix_ms,
                }),
            }));
        }
        if let Some(revoked) = self.tools.grants().revoke(&request.session_id) {
            let mut audited = record(AuditOutcome::Revoke);
            audited.project_id = revoked.project_id;
            if let Err(e) = self.tools.audit().append(&audited) {
                return Err(e.into());
            }
        }
        Ok(Response::new(SetSessionGrantResponse { grant: None }))
    }

    async fn list_session_grants(
        &self,
        request: Request<ListSessionGrantsRequest>,
    ) -> Result<Response<ListSessionGrantsResponse>, Status> {
        let request = request.into_inner();
        let caller = match self.tools.callers().resolve(&request.session_token).await {
            Some(caller) => caller,
            None => {
                let mut record =
                    AuditRecord::base(crate::audit::mint_audit_id(), AuditOutcome::Refused, "", "");
                record.tool = "ListSessionGrants".to_string();
                let refusal = Refusal::new(
                    RefusalCode::PermissionDenied,
                    "the session token does not resolve to a caller this daemon knows",
                );
                return Err(self.audited_refusal(record, refusal));
            }
        };
        if caller.is_agent() {
            let mut record = AuditRecord::base(
                crate::audit::mint_audit_id(),
                AuditOutcome::Refused,
                caller.principal_as_str(),
                &caller.login,
            );
            record.tool = "ListSessionGrants".to_string();
            let refusal = Refusal::new(
                RefusalCode::PermissionDenied,
                "a session's agent cannot list the session grants; only the operator may",
            );
            return Err(self.audited_refusal(record, refusal));
        }
        let grants = self
            .tools
            .grants()
            .list()
            .into_iter()
            .map(|grant| SessionGrant {
                session_id: grant.session_id,
                project_id: grant.project_id,
                granted_by: grant.granted_by,
                granted_at_unix_ms: grant.granted_at_unix_ms,
            })
            .collect();
        Ok(Response::new(ListSessionGrantsResponse { grants }))
    }

    async fn list_audit_entries(
        &self,
        request: Request<ListAuditEntriesRequest>,
    ) -> Result<Response<ListAuditEntriesResponse>, Status> {
        let request = request.into_inner();
        let caller = match self.tools.callers().resolve(&request.session_token).await {
            Some(caller) => caller,
            None => {
                let mut record =
                    AuditRecord::base(crate::audit::mint_audit_id(), AuditOutcome::Refused, "", "");
                record.tool = "ListAuditEntries".to_string();
                let refusal = Refusal::new(
                    RefusalCode::PermissionDenied,
                    "the session token does not resolve to a caller this daemon knows",
                );
                return Err(self.audited_refusal(record, refusal));
            }
        };
        if caller.is_agent() {
            let mut record = AuditRecord::base(
                crate::audit::mint_audit_id(),
                AuditOutcome::Refused,
                caller.principal_as_str(),
                &caller.login,
            );
            record.tool = "ListAuditEntries".to_string();
            let refusal = Refusal::new(
                RefusalCode::PermissionDenied,
                "a session's agent cannot read the audit trail; only the operator may",
            );
            return Err(self.audited_refusal(record, refusal));
        }
        let limit = if request.limit == 0 {
            DEFAULT_AUDIT_LIMIT
        } else {
            request.limit as usize
        };
        let entries = self
            .tools
            .audit()
            .latest(limit)
            .map_err(|e| Status::unavailable(format!("the audit trail could not be read: {e}")))?
            .into_iter()
            .map(|record| tddy_service::proto::app_debug::AuditEntry {
                audit_id: record.audit_id,
                at_unix_ms: record.at_unix_ms,
                phase: record.phase.as_str().to_string(),
                session_id: record.session_id,
                project_id: record.project_id,
                principal: record.principal,
                login: record.login,
                tool: record.tool,
                window_id: record.window_id,
                reason: record.reason,
            })
            .collect();
        Ok(Response::new(ListAuditEntriesResponse { entries }))
    }

    /// `#app-debug` n2: a page's answer to a `WindowRequest`, delivered through the pump.
    async fn answer_request(
        &self,
        request: Request<AnswerRequestRequest>,
    ) -> Result<Response<AnswerRequestResponse>, Status> {
        let _ = request;
        // TODO(logs): implement
        unimplemented!("TODO(logs): implement AppDebugService::answer_request")
    }
}
