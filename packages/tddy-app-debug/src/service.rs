//! `app_debug.AppDebugService`: window attach, the operator's session grants, the audit listing.
//! Every method refuses a token carrying the agent principal.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_rpc::{Request, Response, Status};
use tddy_service::proto::app_debug::{
    AnswerRequestRequest, AnswerRequestResponse, AppDebugService, AttachWindowRequest,
    ListAuditEntriesRequest, ListAuditEntriesResponse, ListSessionGrantsRequest,
    ListSessionGrantsResponse, SetSessionGrantRequest, SetSessionGrantResponse,
};

use crate::windows::AttachedWindowStream;
use crate::AppDebug;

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
}

#[async_trait]
impl AppDebugService for AppDebugServiceImpl {
    type AttachWindowStream = AttachedWindowStream;

    async fn attach_window(
        &self,
        request: Request<AttachWindowRequest>,
    ) -> Result<Response<Self::AttachWindowStream>, Status> {
        let _ = (&self.tools, request);
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement AppDebugService::attach_window")
    }

    async fn set_session_grant(
        &self,
        request: Request<SetSessionGrantRequest>,
    ) -> Result<Response<SetSessionGrantResponse>, Status> {
        let _ = request;
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement AppDebugService::set_session_grant")
    }

    async fn list_session_grants(
        &self,
        request: Request<ListSessionGrantsRequest>,
    ) -> Result<Response<ListSessionGrantsResponse>, Status> {
        let _ = request;
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement AppDebugService::list_session_grants")
    }

    async fn list_audit_entries(
        &self,
        request: Request<ListAuditEntriesRequest>,
    ) -> Result<Response<ListAuditEntriesResponse>, Status> {
        let _ = request;
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement AppDebugService::list_audit_entries")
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
