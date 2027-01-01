//! Port the eight `session.SessionService` RPCs are implemented against.

use std::pin::Pin;

use async_trait::async_trait;
use futures_util::stream::Stream;
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::session::{
    CloseSessionEvent, CloseSessionPreview, CloseSessionRequest, PreviewCloseSessionRequest,
};
use tddy_service_interface::proto::session::{
    ConnectSessionRequest, ConnectSessionResponse, DeleteSessionRequest, DeleteSessionResponse,
    EnsureProjectHomeSessionRequest, EnsureProjectHomeSessionResponse, GetWorktreeSnapshotRequest,
    GetWorktreeSnapshotResponse, ListSessionsRequest, ListSessionsResponse, RenameSessionRequest,
    RenameSessionResponse, ResumeSessionRequest, ResumeSessionResponse, SessionListEvent,
    SignalSessionRequest, SignalSessionResponse, StartSessionEvent, StartSessionRequest,
    StartSessionResponse, WatchSessionsRequest,
};

/// Server-streaming output for [`SessionHandler::stream_start_session`].
pub type SessionStartEventStream =
    Pin<Box<dyn Stream<Item = Result<StartSessionEvent, Status>> + Send>>;

/// Server-streaming output for [`SessionHandler::stream_resume_session`] (`#live-truth` 2/5).
pub type ResumeSessionEventStream = Pin<
    Box<
        dyn Stream<
                Item = Result<tddy_service_interface::proto::session::ResumeSessionEvent, Status>,
            > + Send,
    >,
>;

/// Server-streaming output for [`SessionHandler::stream_ensure_project_home_session`].
pub type EnsureProjectHomeSessionEventStream = Pin<
    Box<
        dyn Stream<
                Item = Result<
                    tddy_service_interface::proto::session::EnsureProjectHomeSessionEvent,
                    Status,
                >,
            > + Send,
    >,
>;

/// Server-streaming output for [`SessionHandler::close_session`].
pub type CloseSessionEventStream =
    Pin<Box<dyn Stream<Item = Result<CloseSessionEvent, Status>> + Send>>;

/// Server-streaming output for [`SessionHandler::watch_sessions`].
pub type SessionListEventStream =
    Pin<Box<dyn Stream<Item = Result<SessionListEvent, Status>> + Send>>;

/// What the nine session-lifecycle RPCs need from the host process.
#[async_trait]
pub trait SessionHandler: Send + Sync {
    async fn list_sessions(
        &self,
        request: Request<ListSessionsRequest>,
    ) -> Result<Response<ListSessionsResponse>, Status>;

    async fn start_session(
        &self,
        request: Request<StartSessionRequest>,
    ) -> Result<Response<StartSessionResponse>, Status>;

    async fn stream_start_session(
        &self,
        request: Request<StartSessionRequest>,
    ) -> Result<Response<SessionStartEventStream>, Status>;

    async fn connect_session(
        &self,
        request: Request<ConnectSessionRequest>,
    ) -> Result<Response<ConnectSessionResponse>, Status>;

    async fn resume_session(
        &self,
        request: Request<ResumeSessionRequest>,
    ) -> Result<Response<ResumeSessionResponse>, Status>;

    /// [`Self::resume_session`], streaming its progress, then its result (`#live-truth` 2/5).
    async fn stream_resume_session(
        &self,
        request: Request<tddy_service_interface::proto::session::StreamResumeSessionRequest>,
    ) -> Result<Response<ResumeSessionEventStream>, Status>;

    /// [`Self::ensure_project_home_session`], streaming its progress, then its result.
    async fn stream_ensure_project_home_session(
        &self,
        request: Request<EnsureProjectHomeSessionRequest>,
    ) -> Result<Response<EnsureProjectHomeSessionEventStream>, Status>;

    /// Start, resume, or return the project's project-home session (`#project-home` 4/7).
    async fn ensure_project_home_session(
        &self,
        request: Request<EnsureProjectHomeSessionRequest>,
    ) -> Result<Response<EnsureProjectHomeSessionResponse>, Status>;

    async fn signal_session(
        &self,
        request: Request<SignalSessionRequest>,
    ) -> Result<Response<SignalSessionResponse>, Status>;

    async fn delete_session(
        &self,
        request: Request<DeleteSessionRequest>,
    ) -> Result<Response<DeleteSessionResponse>, Status>;

    /// Record or clear the session's name in its `.session.yaml`.
    async fn rename_session(
        &self,
        request: Request<RenameSessionRequest>,
    ) -> Result<Response<RenameSessionResponse>, Status>;

    async fn get_worktree_snapshot(
        &self,
        request: Request<GetWorktreeSnapshotRequest>,
    ) -> Result<Response<GetWorktreeSnapshotResponse>, Status>;

    /// What closing the session would lose (docs/ft/daemon/session-liveness.md § Closing a session).
    async fn preview_close_session(
        &self,
        request: Request<PreviewCloseSessionRequest>,
    ) -> Result<Response<CloseSessionPreview>, Status>;

    /// Terminate every agent tab of the session, then remove every worktree it owns, as one task.
    async fn close_session(
        &self,
        request: Request<CloseSessionRequest>,
    ) -> Result<Response<CloseSessionEventStream>, Status>;

    /// Follow the caller's session list: a snapshot, then upserts and removals (`WatchSessions`).
    async fn watch_sessions(
        &self,
        request: Request<WatchSessionsRequest>,
    ) -> Result<Response<SessionListEventStream>, Status> {
        // Default for hosts that serve no session list of their own: the daemon host
        // overrides this over its one feed per OS user (`SessionListFeeds`).
        let _ = request;
        Err(Status::unimplemented(
            "WatchSessions is not served by this host yet",
        ))
    }

    /// Remove a start that ended without a session from the caller's list (`#start-tab` 3/8).
    async fn dismiss_session_start(
        &self,
        request: Request<tddy_service_interface::proto::session::DismissSessionStartRequest>,
    ) -> Result<Response<tddy_service_interface::proto::session::DismissSessionStartResponse>, Status>
    {
        // Default for hosts that list no starts: the daemon host overrides it.
        let _ = request;
        Err(Status::unimplemented(
            "DismissSessionStart is not served by this host",
        ))
    }
}
