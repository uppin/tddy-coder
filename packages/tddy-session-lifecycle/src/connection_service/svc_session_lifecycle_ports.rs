//! Family C — host side of [`tddy_session_lifecycle::SessionHandler`].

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

use crate::SessionHandler;

use super::DaemonSessionHost;

#[async_trait]
impl SessionHandler for DaemonSessionHost {
    async fn list_sessions(
        &self,
        request: Request<tddy_service_interface::proto::session::ListSessionsRequest>,
    ) -> Result<Response<tddy_service_interface::proto::session::ListSessionsResponse>, Status>
    {
        self.launch_sessions()
            .list_sessions_at_session_coordinate(request)
            .await
    }

    async fn start_session(
        &self,
        request: Request<tddy_service_interface::proto::session::StartSessionRequest>,
    ) -> Result<Response<tddy_service_interface::proto::session::StartSessionResponse>, Status>
    {
        self.launch_sessions()
            .start_session_at_session_coordinate(request)
            .await
    }

    async fn stream_start_session(
        &self,
        request: Request<tddy_service_interface::proto::session::StartSessionRequest>,
    ) -> Result<Response<crate::SessionStartEventStream>, Status> {
        use super::family_proto_bridge::wire_same;

        let response = self
            .launch_sessions()
            .stream_start_session_at_session_coordinate(request)
            .await?;
        let rx = response.into_inner().into_receiver();
        let stream = futures_util::stream::unfold(rx, |mut rx| async {
            match rx.recv().await {
                Some(Ok(ev)) => match wire_same(&ev) {
                    Ok(session_ev) => Some((Ok(session_ev), rx)),
                    Err(status) => Some((Err(status), rx)),
                },
                Some(Err(status)) => Some((Err(status), rx)),
                None => None,
            }
        });
        Ok(Response::new(Box::pin(stream)))
    }

    async fn connect_session(
        &self,
        request: Request<tddy_service_interface::proto::session::ConnectSessionRequest>,
    ) -> Result<Response<tddy_service_interface::proto::session::ConnectSessionResponse>, Status>
    {
        self.launch_sessions()
            .connect_session_at_session_coordinate(request)
            .await
    }

    async fn resume_session(
        &self,
        request: Request<tddy_service_interface::proto::session::ResumeSessionRequest>,
    ) -> Result<Response<tddy_service_interface::proto::session::ResumeSessionResponse>, Status>
    {
        self.launch_sessions()
            .resume_session_at_session_coordinate(request)
            .await
    }

    async fn ensure_project_home_session(
        &self,
        request: Request<EnsureProjectHomeSessionRequest>,
    ) -> Result<Response<EnsureProjectHomeSessionResponse>, Status> {
        self.launch_sessions()
            .ensure_project_home_session_at_session_coordinate(request)
            .await
    }

    async fn stream_resume_session(
        &self,
        request: Request<tddy_service_interface::proto::session::StreamResumeSessionRequest>,
    ) -> Result<Response<crate::ResumeSessionEventStream>, Status> {
        use tddy_service_interface::proto::session::{ResumeMode, StartSessionEvent};
        let req = request.into_inner();
        // An unknown mode is the caller's error, never a silently different resume.
        let mode = ResumeMode::try_from(req.mode)
            .map_err(|_| Status::invalid_argument(format!("unknown resume mode {}", req.mode)))?;
        let (progress_tx, progress_rx) =
            tokio::sync::mpsc::unbounded_channel::<Result<StartSessionEvent, Status>>();
        let task = self.launch_sessions().spawn_resume_reporting_to(
            ResumeSessionRequest {
                session_token: req.session_token,
                session_id: req.session_id,
                legacy_connect: req.legacy_connect,
            },
            mode,
            progress_tx,
        );
        let stream = futures_util::stream::unfold(
            (progress_rx, Some(task)),
            |(mut progress_rx, task)| async move {
                loop {
                    match progress_rx.recv().await {
                        Some(Ok(event)) => match resume_event_of_start_event(event) {
                            Some(resume_event) => {
                                return Some((Ok(resume_event), (progress_rx, task)));
                            }
                            None => continue,
                        },
                        Some(Err(status)) => return Some((Err(status), (progress_rx, task))),
                        None => {
                            let task = task?;
                            let outcome = streamed_resume_outcome(task.await);
                            return Some((outcome, (progress_rx, None)));
                        }
                    }
                }
            },
        );
        Ok(Response::new(Box::pin(stream)))
    }

    async fn stream_ensure_project_home_session(
        &self,
        request: Request<EnsureProjectHomeSessionRequest>,
    ) -> Result<Response<crate::EnsureProjectHomeSessionEventStream>, Status> {
        use tddy_service_interface::proto::session::StartSessionEvent;
        let (progress_tx, progress_rx) =
            tokio::sync::mpsc::unbounded_channel::<Result<StartSessionEvent, Status>>();
        let task = self
            .launch_sessions()
            .spawn_ensure_project_home_reporting_to(request.into_inner(), progress_tx)
            .await?;
        let stream = futures_util::stream::unfold(
            (progress_rx, Some(task)),
            |(mut progress_rx, task)| async move {
                loop {
                    match progress_rx.recv().await {
                        Some(Ok(event)) => match ensure_event_of_start_event(event) {
                            Some(ensure_event) => {
                                return Some((Ok(ensure_event), (progress_rx, task)));
                            }
                            None => continue,
                        },
                        Some(Err(status)) => return Some((Err(status), (progress_rx, task))),
                        None => {
                            let task = task?;
                            let outcome = streamed_ensure_outcome(task.await);
                            return Some((outcome, (progress_rx, None)));
                        }
                    }
                }
            },
        );
        Ok(Response::new(Box::pin(stream)))
    }

    async fn signal_session(
        &self,
        request: Request<tddy_service_interface::proto::session::SignalSessionRequest>,
    ) -> Result<Response<tddy_service_interface::proto::session::SignalSessionResponse>, Status>
    {
        self.launch_sessions()
            .signal_session_at_session_coordinate(request)
            .await
    }

    async fn delete_session(
        &self,
        request: Request<tddy_service_interface::proto::session::DeleteSessionRequest>,
    ) -> Result<Response<tddy_service_interface::proto::session::DeleteSessionResponse>, Status>
    {
        self.launch_sessions()
            .delete_session_at_session_coordinate(request)
            .await
    }

    async fn rename_session(
        &self,
        request: Request<RenameSessionRequest>,
    ) -> Result<Response<RenameSessionResponse>, Status> {
        self.launch_sessions()
            .rename_session_at_session_coordinate(request)
            .await
    }

    async fn dismiss_session_start(
        &self,
        request: Request<tddy_service_interface::proto::session::DismissSessionStartRequest>,
    ) -> Result<Response<tddy_service_interface::proto::session::DismissSessionStartResponse>, Status>
    {
        self.launch_sessions()
            .dismiss_session_start_at_session_coordinate(request)
            .await
    }

    async fn get_worktree_snapshot(
        &self,
        request: Request<tddy_service_interface::proto::session::GetWorktreeSnapshotRequest>,
    ) -> Result<Response<tddy_service_interface::proto::session::GetWorktreeSnapshotResponse>, Status>
    {
        self.launch_sessions()
            .get_worktree_snapshot_at_session_coordinate(request)
            .await
    }

    async fn preview_close_session(
        &self,
        request: Request<PreviewCloseSessionRequest>,
    ) -> Result<Response<CloseSessionPreview>, Status> {
        self.preview_close_session_at_host(request).await
    }

    async fn close_session(
        &self,
        request: Request<CloseSessionRequest>,
    ) -> Result<Response<crate::CloseSessionEventStream>, Status> {
        self.close_session_at_host(request).await
    }

    async fn watch_sessions(
        &self,
        request: Request<tddy_service_interface::proto::session::WatchSessionsRequest>,
    ) -> Result<Response<crate::SessionListEventStream>, Status> {
        let req = request.into_inner();
        let launch = self.launch_sessions();
        let os_user = launch.os_user_for_token(&req.session_token)?;
        let (feed, created) = launch.session_list_feed_for_user(&os_user, &req.session_token)?;
        if created {
            // Nudge the new feed from this host's notification bus: a notification for this
            // user means their list may have changed. Held weakly so the forwarder ends with
            // the feed; without a client relay on the bus there is nothing to subscribe to
            // and the feed's 30 s fallback covers it.
            if let Some(mut notifications) = self
                .session_notification_bus()
                .and_then(|bus| bus.subscribe_clients())
            {
                let weak = std::sync::Arc::downgrade(&feed);
                tokio::spawn(async move {
                    loop {
                        match notifications.recv().await {
                            Ok(notification) if notification.os_user == os_user => {
                                let Some(feed) = weak.upgrade() else { return };
                                feed.nudge();
                            }
                            Ok(_) => {}
                            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                            Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
                        }
                    }
                });
            }
        }
        // The feed's stream already carries the error a broken feed ends with — the
        // watcher's own layer, which owns the stream, surfaces it; no mapping needed.
        let stream = feed.watch(req.include_peers, req.include_starts);
        Ok(Response::new(Box::pin(stream)))
    }
}

/// Legacy direct calls on [`DaemonSessionHost`] in acceptance tests and internal helpers.
#[async_trait]
impl SessionService for DaemonSessionHost {
    type StreamStartSessionStream = crate::SessionStartEventStream;
    type CloseSessionStream = crate::CloseSessionEventStream;
    type WatchSessionsStream = crate::SessionListEventStream;
    type StreamResumeSessionStream = crate::ResumeSessionEventStream;
    type StreamEnsureProjectHomeSessionStream = crate::EnsureProjectHomeSessionEventStream;

    async fn list_sessions(
        &self,
        request: Request<ListSessionsRequest>,
    ) -> Result<Response<ListSessionsResponse>, Status> {
        SessionHandler::list_sessions(self, request).await
    }

    async fn start_session(
        &self,
        request: Request<StartSessionRequest>,
    ) -> Result<Response<StartSessionResponse>, Status> {
        SessionHandler::start_session(self, request).await
    }

    async fn stream_start_session(
        &self,
        request: Request<StartSessionRequest>,
    ) -> Result<Response<Self::StreamStartSessionStream>, Status> {
        SessionHandler::stream_start_session(self, request).await
    }

    async fn connect_session(
        &self,
        request: Request<ConnectSessionRequest>,
    ) -> Result<Response<ConnectSessionResponse>, Status> {
        SessionHandler::connect_session(self, request).await
    }

    async fn resume_session(
        &self,
        request: Request<ResumeSessionRequest>,
    ) -> Result<Response<ResumeSessionResponse>, Status> {
        SessionHandler::resume_session(self, request).await
    }

    async fn ensure_project_home_session(
        &self,
        request: Request<EnsureProjectHomeSessionRequest>,
    ) -> Result<Response<EnsureProjectHomeSessionResponse>, Status> {
        SessionHandler::ensure_project_home_session(self, request).await
    }

    async fn stream_resume_session(
        &self,
        request: Request<tddy_service_interface::proto::session::StreamResumeSessionRequest>,
    ) -> Result<Response<Self::StreamResumeSessionStream>, Status> {
        SessionHandler::stream_resume_session(self, request).await
    }

    async fn stream_ensure_project_home_session(
        &self,
        request: Request<EnsureProjectHomeSessionRequest>,
    ) -> Result<Response<Self::StreamEnsureProjectHomeSessionStream>, Status> {
        SessionHandler::stream_ensure_project_home_session(self, request).await
    }

    async fn signal_session(
        &self,
        request: Request<SignalSessionRequest>,
    ) -> Result<Response<SignalSessionResponse>, Status> {
        SessionHandler::signal_session(self, request).await
    }

    async fn delete_session(
        &self,
        request: Request<DeleteSessionRequest>,
    ) -> Result<Response<DeleteSessionResponse>, Status> {
        SessionHandler::delete_session(self, request).await
    }

    async fn rename_session(
        &self,
        request: Request<RenameSessionRequest>,
    ) -> Result<Response<RenameSessionResponse>, Status> {
        SessionHandler::rename_session(self, request).await
    }

    async fn get_worktree_snapshot(
        &self,
        request: Request<GetWorktreeSnapshotRequest>,
    ) -> Result<Response<GetWorktreeSnapshotResponse>, Status> {
        SessionHandler::get_worktree_snapshot(self, request).await
    }

    async fn preview_close_session(
        &self,
        request: Request<PreviewCloseSessionRequest>,
    ) -> Result<Response<CloseSessionPreview>, Status> {
        SessionHandler::preview_close_session(self, request).await
    }

    async fn close_session(
        &self,
        request: Request<CloseSessionRequest>,
    ) -> Result<Response<Self::CloseSessionStream>, Status> {
        SessionHandler::close_session(self, request).await
    }

    async fn watch_sessions(
        &self,
        request: Request<tddy_service_interface::proto::session::WatchSessionsRequest>,
    ) -> Result<Response<Self::WatchSessionsStream>, Status> {
        SessionHandler::watch_sessions(self, request).await
    }

    async fn dismiss_session_start(
        &self,
        request: Request<tddy_service_interface::proto::session::DismissSessionStartRequest>,
    ) -> Result<Response<tddy_service_interface::proto::session::DismissSessionStartResponse>, Status>
    {
        SessionHandler::dismiss_session_start(self, request).await
    }
}

impl DaemonSessionHost {
    #[must_use]
    pub fn session_lifecycle_service(
        self: &std::sync::Arc<Self>,
    ) -> crate::SessionServiceImpl<Self> {
        crate::SessionServiceImpl::new(std::sync::Arc::clone(self))
    }

    #[must_use]
    pub fn session_lifecycle_entry(self: &std::sync::Arc<Self>) -> tddy_rpc::ServiceEntry {
        crate::build_session_entry(self.session_lifecycle_service())
    }
}

/// The resume-shaped event a progress-sink event carries (`#live-truth` 2/5): the phases,
/// keep-alives and remote calls the resume reports, in the stream's own event type. The kinds a
/// resume never reports are logged and left out, rather than guessed at.
fn resume_event_of_start_event(
    event: tddy_service_interface::proto::session::StartSessionEvent,
) -> Option<tddy_service_interface::proto::session::ResumeSessionEvent> {
    use tddy_service_interface::proto::session::resume_session_event::Event;
    event_of_start_event(
        event,
        Event::Phase,
        Event::KeepAlive,
        Event::RemoteCall,
        Event::RemoteCallActivity,
        "StreamResumeSession",
    )
    .map(|event| tddy_service_interface::proto::session::ResumeSessionEvent { event: Some(event) })
}

/// The ensure-shaped event a progress-sink event carries (`#live-truth` 2/5), as
/// [`resume_event_of_start_event`] is for the resume.
fn ensure_event_of_start_event(
    event: tddy_service_interface::proto::session::StartSessionEvent,
) -> Option<tddy_service_interface::proto::session::EnsureProjectHomeSessionEvent> {
    use tddy_service_interface::proto::session::ensure_project_home_session_event::Event;
    event_of_start_event(
        event,
        Event::Phase,
        Event::KeepAlive,
        Event::RemoteCall,
        Event::RemoteCallActivity,
        "StreamEnsureProjectHomeSession",
    )
    .map(
        |event| tddy_service_interface::proto::session::EnsureProjectHomeSessionEvent {
            event: Some(event),
        },
    )
}

/// The streamed event `event` carries, mapped onto `Event`'s kinds through the oneof's own
/// variants. The four progress kinds are the ones a streamed resume or ensure reports; the rest
/// are a start's, and a stream that receives one names it instead of relaying it.
fn event_of_start_event<ProgressEvent>(
    event: tddy_service_interface::proto::session::StartSessionEvent,
    as_phase: impl Fn(tddy_service_interface::proto::session::StartPhase) -> ProgressEvent,
    as_keep_alive: impl Fn(tddy_service_interface::proto::session::StartKeepAlive) -> ProgressEvent,
    as_remote_call: impl Fn(tddy_service_interface::proto::session::StartRemoteCall) -> ProgressEvent,
    as_remote_call_activity: impl Fn(
        tddy_service_interface::proto::session::StartRemoteCallActivity,
    ) -> ProgressEvent,
    rpc: &str,
) -> Option<ProgressEvent> {
    use tddy_service_interface::proto::session::start_session_event::Event as StartEvent;
    let kind = event.event?;
    Some(match kind {
        StartEvent::Phase(phase) => as_phase(phase),
        StartEvent::KeepAlive(keep_alive) => as_keep_alive(keep_alive),
        StartEvent::RemoteCall(remote_call) => as_remote_call(remote_call),
        StartEvent::RemoteCallActivity(remote_call_activity) => {
            as_remote_call_activity(remote_call_activity)
        }
        other => {
            log::warn!(
                "{rpc}: ignoring a start event a streamed resume does not report: {other:?}"
            );
            return None;
        }
    })
}

/// The streamed resume's outcome once its task has finished: the unary resume's result as the
/// stream's terminal event, or the failure that ends the stream.
fn streamed_resume_outcome(
    finished: Result<
        Result<
            tddy_rpc::Response<tddy_service_interface::proto::session::ResumeSessionResponse>,
            Status,
        >,
        tokio::task::JoinError,
    >,
) -> Result<tddy_service_interface::proto::session::ResumeSessionEvent, Status> {
    use tddy_service_interface::proto::session::resume_session_event::Event;
    match finished {
        Ok(Ok(resumed)) => Ok(tddy_service_interface::proto::session::ResumeSessionEvent {
            event: Some(Event::Result(resumed.into_inner())),
        }),
        Ok(Err(status)) => Err(status),
        Err(join_error) => Err(Status::internal(format!(
            "the streamed resume's task failed: {join_error}"
        ))),
    }
}

/// The streamed ensure's outcome once its task has finished, as
/// [`streamed_resume_outcome`] is for the resume.
fn streamed_ensure_outcome(
    finished: Result<
        Result<
            tddy_rpc::Response<
                tddy_service_interface::proto::session::EnsureProjectHomeSessionResponse,
            >,
            Status,
        >,
        tokio::task::JoinError,
    >,
) -> Result<tddy_service_interface::proto::session::EnsureProjectHomeSessionEvent, Status> {
    use tddy_service_interface::proto::session::ensure_project_home_session_event::Event;
    match finished {
        Ok(Ok(ensured)) => Ok(
            tddy_service_interface::proto::session::EnsureProjectHomeSessionEvent {
                event: Some(Event::Result(ensured.into_inner())),
            },
        ),
        Ok(Err(status)) => Err(status),
        Err(join_error) => Err(Status::internal(format!(
            "the streamed ensure's task failed: {join_error}"
        ))),
    }
}
