//! Thin `session.SessionService` adapter over a [`SessionHandler`].

use std::sync::Arc;

use async_trait::async_trait;
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::session::{
    CloseSessionPreview, CloseSessionRequest, PreviewCloseSessionRequest,
};
use tddy_service_interface::proto::session::{
    ConnectSessionRequest, ConnectSessionResponse, DeleteSessionRequest, DeleteSessionResponse,
    EnsureProjectHomeSessionRequest, EnsureProjectHomeSessionResponse, GetWorktreeSnapshotRequest,
    GetWorktreeSnapshotResponse, ListSessionsRequest, ListSessionsResponse, RenameSessionRequest,
    RenameSessionResponse, ResumeSessionRequest, ResumeSessionResponse, SessionService,
    SignalSessionRequest, SignalSessionResponse, StartSessionRequest, StartSessionResponse,
};

use crate::handler::{SessionHandler, SessionStartEventStream};

/// Thin `SessionService` adapter over a [`SessionHandler`].
pub struct SessionServiceImpl<H> {
    host: Arc<H>,
}

impl<H> SessionServiceImpl<H> {
    #[must_use]
    pub fn new(host: Arc<H>) -> Self {
        Self { host }
    }
}

#[async_trait]
impl<H: SessionHandler + 'static> SessionService for SessionServiceImpl<H> {
    type StreamStartSessionStream = SessionStartEventStream;
    type CloseSessionStream = crate::CloseSessionEventStream;
    type WatchSessionsStream = crate::SessionListEventStream;
    type StreamResumeSessionStream = crate::ResumeSessionEventStream;
    type StreamEnsureProjectHomeSessionStream = crate::EnsureProjectHomeSessionEventStream;

    async fn list_sessions(
        &self,
        request: Request<ListSessionsRequest>,
    ) -> Result<Response<ListSessionsResponse>, Status> {
        self.host.list_sessions(request).await
    }

    async fn start_session(
        &self,
        request: Request<StartSessionRequest>,
    ) -> Result<Response<StartSessionResponse>, Status> {
        self.host.start_session(request).await
    }

    async fn stream_start_session(
        &self,
        request: Request<StartSessionRequest>,
    ) -> Result<Response<Self::StreamStartSessionStream>, Status> {
        self.host.stream_start_session(request).await
    }

    async fn connect_session(
        &self,
        request: Request<ConnectSessionRequest>,
    ) -> Result<Response<ConnectSessionResponse>, Status> {
        self.host.connect_session(request).await
    }

    async fn resume_session(
        &self,
        request: Request<ResumeSessionRequest>,
    ) -> Result<Response<ResumeSessionResponse>, Status> {
        self.host.resume_session(request).await
    }

    async fn stream_resume_session(
        &self,
        request: Request<tddy_service_interface::proto::session::StreamResumeSessionRequest>,
    ) -> Result<Response<Self::StreamResumeSessionStream>, Status> {
        self.host.stream_resume_session(request).await
    }

    async fn stream_ensure_project_home_session(
        &self,
        request: Request<EnsureProjectHomeSessionRequest>,
    ) -> Result<Response<Self::StreamEnsureProjectHomeSessionStream>, Status> {
        self.host.stream_ensure_project_home_session(request).await
    }

    async fn ensure_project_home_session(
        &self,
        request: Request<EnsureProjectHomeSessionRequest>,
    ) -> Result<Response<EnsureProjectHomeSessionResponse>, Status> {
        self.host.ensure_project_home_session(request).await
    }

    async fn signal_session(
        &self,
        request: Request<SignalSessionRequest>,
    ) -> Result<Response<SignalSessionResponse>, Status> {
        self.host.signal_session(request).await
    }

    async fn delete_session(
        &self,
        request: Request<DeleteSessionRequest>,
    ) -> Result<Response<DeleteSessionResponse>, Status> {
        self.host.delete_session(request).await
    }

    async fn rename_session(
        &self,
        request: Request<RenameSessionRequest>,
    ) -> Result<Response<RenameSessionResponse>, Status> {
        self.host.rename_session(request).await
    }

    async fn get_worktree_snapshot(
        &self,
        request: Request<GetWorktreeSnapshotRequest>,
    ) -> Result<Response<GetWorktreeSnapshotResponse>, Status> {
        self.host.get_worktree_snapshot(request).await
    }

    async fn preview_close_session(
        &self,
        request: Request<PreviewCloseSessionRequest>,
    ) -> Result<Response<CloseSessionPreview>, Status> {
        self.host.preview_close_session(request).await
    }

    async fn close_session(
        &self,
        request: Request<CloseSessionRequest>,
    ) -> Result<Response<Self::CloseSessionStream>, Status> {
        self.host.close_session(request).await
    }

    async fn watch_sessions(
        &self,
        request: Request<tddy_service_interface::proto::session::WatchSessionsRequest>,
    ) -> Result<Response<Self::WatchSessionsStream>, Status> {
        self.host.watch_sessions(request).await
    }

    async fn dismiss_session_start(
        &self,
        request: Request<tddy_service_interface::proto::session::DismissSessionStartRequest>,
    ) -> Result<Response<tddy_service_interface::proto::session::DismissSessionStartResponse>, Status>
    {
        self.host.dismiss_session_start(request).await
    }
}

/// Registers `session.SessionService` on the RPC transport.
#[must_use]
pub fn build_session_entry<H>(service: SessionServiceImpl<H>) -> tddy_rpc::ServiceEntry
where
    H: SessionHandler + 'static,
{
    use tddy_service_interface::proto::session::SessionServiceServer;

    tddy_rpc::ServiceEntry {
        name: "session.SessionService",
        service: Arc::new(SessionServiceServer::new(service)) as Arc<dyn tddy_rpc::RpcService>,
    }
}
