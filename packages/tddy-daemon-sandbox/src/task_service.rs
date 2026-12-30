//! TaskServiceImpl — maps the `tasks.TaskService` RPC trait to the shared `TaskRegistry`.

use crate::task_view::follow_log;
use crate::task_view::handle_to_proto;
use crate::task_view::log_line_to_proto;
use crate::task_view::non_empty;
use crate::task_view::registry_event_to_list_event;
use crate::task_view::task_state_from_proto;
use crate::task_view::task_status_to_proto;
use async_trait::async_trait;
use tddy_daemon_kernel_api::api::SessionUserResolver;
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::tasks::{
    task_list_event, CancelTaskRequest, CancelTaskResponse, GetTaskRequest, GetTaskResponse,
    GrepTaskOutputRequest, GrepTaskOutputResponse, ListTasksRequest, ListTasksResponse,
    ReadTaskOutputRequest, ReadTaskOutputResponse, SendInputRequest, SendInputResponse,
    TaskGrepMatch, TaskListEvent, TaskOutputEvent, TaskService, WatchTaskListRequest,
    WatchTaskRequest,
};
use tddy_task::{TaskFilter, TaskId, TaskRegistry};
use tokio_stream::wrappers::ReceiverStream;

/// Implementation of the `tasks.TaskService` RPC service.
pub struct TaskServiceImpl {
    registry: TaskRegistry,
    user_resolver: SessionUserResolver,
    peers: Option<PeerTasks>,
}

/// Where a request naming another daemon's task is forwarded, and which daemon this one is.
struct PeerTasks {
    room: tddy_daemon_kernel_api::api::peer_forwarding::CommonRoom,
    local_instance_id: String,
}

impl TaskServiceImpl {
    pub fn new(registry: TaskRegistry, user_resolver: SessionUserResolver) -> Self {
        Self {
            registry,
            user_resolver,
            peers: None,
        }
    }

    /// Forward a `CancelTask` whose `daemon_instance_id` names another daemon to that daemon over
    /// `room`; a request naming this daemon (`local_instance_id`), or none, is served here.
    pub fn forwarding_to_peers(
        mut self,
        room: tddy_daemon_kernel_api::api::peer_forwarding::CommonRoom,
        local_instance_id: &str,
    ) -> Self {
        self.peers = Some(PeerTasks {
            room,
            local_instance_id: local_instance_id.to_string(),
        });
        self
    }

    fn authenticate(&self, token: &str) -> Result<String, Status> {
        (self.user_resolver)(token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session token"))
    }
}

#[async_trait]
impl TaskService for TaskServiceImpl {
    type WatchTaskStream = ReceiverStream<Result<TaskOutputEvent, Status>>;
    type WatchTaskListStream = ReceiverStream<Result<TaskListEvent, Status>>;

    async fn list_tasks(
        &self,
        request: Request<ListTasksRequest>,
    ) -> Result<Response<ListTasksResponse>, Status> {
        let req = request.into_inner();
        let _user = self.authenticate(&req.session_token)?;
        // TODO(green): scope listed tasks to the caller's own sessions once per-session scoping is
        // implemented — the `session_id` field below is an operator's query filter, not scoping.
        let filter = TaskFilter {
            kind_prefix: non_empty(req.kind_prefix.clone()),
            host: non_empty(req.host.clone()),
            session_id: non_empty(req.session_id.clone()),
            states: req
                .states
                .iter()
                .filter_map(|state| task_state_from_proto(*state))
                .collect(),
        };
        let tasks = self.registry.list_matching(&filter).await;
        let infos = tasks.iter().map(|h| handle_to_proto(h)).collect();
        Ok(Response::new(ListTasksResponse { tasks: infos }))
    }

    async fn get_task(
        &self,
        request: Request<GetTaskRequest>,
    ) -> Result<Response<GetTaskResponse>, Status> {
        let req = request.into_inner();
        let _user = self.authenticate(&req.session_token)?;
        let task_id = tddy_task::TaskId(req.task_id);
        let handle = self
            .registry
            .get(&task_id)
            .await
            .ok_or_else(|| Status::not_found("task not found"))?;
        Ok(Response::new(GetTaskResponse {
            task: Some(handle_to_proto(&handle)),
        }))
    }

    async fn watch_task(
        &self,
        request: Request<WatchTaskRequest>,
    ) -> Result<Response<Self::WatchTaskStream>, Status> {
        let req = request.into_inner();
        let _user = self.authenticate(&req.session_token)?;

        // Reject remote daemon_instance_id — streaming forward is deferred.
        if !req.daemon_instance_id.is_empty() {
            return Err(Status::failed_precondition(
                "WatchTask does not support remote daemon_instance_id in this version",
            ));
        }

        let task_id = tddy_task::TaskId(req.task_id.clone());
        let handle = self
            .registry
            .get(&task_id)
            .await
            .ok_or_else(|| Status::not_found("task not found"))?;

        // Pick the channel to watch.
        let channel = if req.channel_id.is_empty() {
            handle.channels().first().cloned()
        } else {
            handle.channel(&req.channel_id)
        };
        let channel = channel.ok_or_else(|| Status::not_found("channel not found"))?;

        let (tx, rx) = tokio::sync::mpsc::channel(256);
        let channel_id = channel.channel_id.clone();
        let log = if channel.kind == tddy_task::ChannelKind::Log {
            Some(
                handle
                    .log()
                    .ok_or_else(|| Status::failed_precondition("the task has no line log"))?,
            )
        } else {
            None
        };
        let from_offset = req.from_offset;

        tokio::spawn(async move {
            if let Some(log) = log {
                // A log channel has no byte capture: replay log lines, then follow live ones.
                follow_log(handle, log, channel_id, from_offset, tx).await;
                return;
            }

            // Subscribe FIRST so we don't miss any live bytes.
            let mut live_rx = channel.subscribe();
            // Subscribe to status changes before the live-stream loop so a terminal transition
            // that fires while live_rx.recv() is blocking unblocks the select immediately.
            let mut status_rx = handle.status_watch();

            // Replay the capture buffer.
            let replay = channel.replay_capture();
            if !replay.is_empty() {
                let _ = tx
                    .send(Ok(TaskOutputEvent {
                        channel_id: channel_id.clone(),
                        data: replay,
                        is_replay: true,
                        status: 0,
                        log_line: None,
                    }))
                    .await;
            }

            // Stream live bytes.
            loop {
                let status = handle.status();
                if status.is_terminal() {
                    // Emit final event with terminal status.
                    let _ = tx
                        .send(Ok(TaskOutputEvent {
                            channel_id: channel_id.clone(),
                            data: vec![],
                            is_replay: false,
                            status: task_status_to_proto(&status),
                            log_line: None,
                        }))
                        .await;
                    break;
                }
                tokio::select! {
                    recv_result = live_rx.recv() => {
                        match recv_result {
                            Ok(data) => {
                                let _ = tx
                                    .send(Ok(TaskOutputEvent {
                                        channel_id: channel_id.clone(),
                                        data: data.to_vec(),
                                        is_replay: false,
                                        status: 0,
                                        log_line: None,
                                    }))
                                    .await;
                            }
                            Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                                log::warn!("WatchTask: lagged by {n} messages on channel {channel_id}");
                            }
                            Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                                // Channel closed — emit terminal event and finish.
                                let terminal_status = handle.status();
                                let _ = tx
                                    .send(Ok(TaskOutputEvent {
                                        channel_id: channel_id.clone(),
                                        data: vec![],
                                        is_replay: false,
                                        status: task_status_to_proto(&terminal_status),
                                        log_line: None,
                                    }))
                                    .await;
                                break;
                            }
                        }
                    }
                    _ = status_rx.changed() => {
                        // Status changed — loop back to check is_terminal() at the top.
                    }
                }
            }
        });

        Ok(Response::new(ReceiverStream::new(rx)))
    }

    async fn cancel_task(
        &self,
        request: Request<CancelTaskRequest>,
    ) -> Result<Response<CancelTaskResponse>, Status> {
        let req = request.into_inner();
        let _user = self.authenticate(&req.session_token)?;
        if let Some(peers) = &self.peers {
            if !req.daemon_instance_id.is_empty()
                && req.daemon_instance_id != peers.local_instance_id
            {
                let peer = req.daemon_instance_id.clone();
                let answer = tddy_daemon_kernel_api::api::peer_calls::forward_cancel_task(
                    &peers.room,
                    &peer,
                    &req,
                )
                .await?;
                return Ok(Response::new(answer));
            }
        }
        let task_id = tddy_task::TaskId(req.task_id);
        let found = self.registry.cancel_task(&task_id).await;
        if found {
            Ok(Response::new(CancelTaskResponse {
                ok: true,
                message: String::new(),
            }))
        } else {
            Err(Status::not_found("task not found"))
        }
    }

    async fn read_task_output(
        &self,
        request: Request<ReadTaskOutputRequest>,
    ) -> Result<Response<ReadTaskOutputResponse>, Status> {
        let req = request.into_inner();
        let _user = self.authenticate(&req.session_token)?;
        if !req.daemon_instance_id.is_empty() {
            return Err(Status::failed_precondition(
                "ReadTaskOutput does not support remote daemon_instance_id in this version",
            ));
        }
        let task_id = TaskId(req.task_id);
        let handle = self
            .registry
            .get(&task_id)
            .await
            .ok_or_else(|| Status::not_found("task not found"))?;
        let log = handle
            .log()
            .ok_or_else(|| Status::failed_precondition("task has no line log"))?;
        // With `from_offset`: up to `limit` lines forward from there. Without: the last `tail`.
        let page = match req.from_offset {
            Some(from_offset) => log.read(from_offset, req.limit as usize),
            None => log.tail(req.tail as usize),
        };
        Ok(Response::new(ReadTaskOutputResponse {
            task: Some(handle_to_proto(&handle)),
            lines: page.lines.iter().map(log_line_to_proto).collect(),
            first_offset: page.first_offset,
            next_offset: page.next_offset,
            truncated_before: page.truncated_before,
        }))
    }

    async fn grep_task_output(
        &self,
        request: Request<GrepTaskOutputRequest>,
    ) -> Result<Response<GrepTaskOutputResponse>, Status> {
        let req = request.into_inner();
        let _user = self.authenticate(&req.session_token)?;
        if !req.daemon_instance_id.is_empty() {
            return Err(Status::failed_precondition(
                "GrepTaskOutput does not support remote daemon_instance_id in this version",
            ));
        }
        let task_id = TaskId(req.task_id);
        let handle = self
            .registry
            .get(&task_id)
            .await
            .ok_or_else(|| Status::not_found("task not found"))?;
        let log = handle
            .log()
            .ok_or_else(|| Status::failed_precondition("task has no line log"))?;
        let query = tddy_task::GrepQuery {
            pattern: req.pattern.clone(),
            case_insensitive: req.case_insensitive,
            context_lines: req.context_lines,
            max_matches: req.max_matches,
        };
        let result = log.grep(&query).map_err(|error| match error {
            tddy_task::TaskLogError::InvalidPattern(_) => {
                Status::invalid_argument(error.to_string())
            }
            other => Status::internal(other.to_string()),
        })?;
        let matches = result
            .matches
            .iter()
            .map(|grep_match| TaskGrepMatch {
                line: Some(log_line_to_proto(&grep_match.line)),
                before: grep_match.before.iter().map(log_line_to_proto).collect(),
                after: grep_match.after.iter().map(log_line_to_proto).collect(),
            })
            .collect();
        Ok(Response::new(GrepTaskOutputResponse {
            matches,
            truncated: result.truncated,
        }))
    }

    async fn send_input(
        &self,
        request: Request<SendInputRequest>,
    ) -> Result<Response<SendInputResponse>, Status> {
        let req = request.into_inner();
        let _user = self.authenticate(&req.session_token)?;
        let task_id = tddy_task::TaskId(req.task_id);
        let handle = self
            .registry
            .get(&task_id)
            .await
            .ok_or_else(|| Status::not_found("task not found"))?;
        let channel = handle
            .channel(&req.channel_id)
            .ok_or_else(|| Status::not_found("channel not found"))?;
        if !channel.accepts_input() {
            return Err(Status::failed_precondition("channel does not accept input"));
        }
        let sent = channel.send_input(bytes::Bytes::from(req.data));
        Ok(Response::new(SendInputResponse {
            ok: sent,
            message: if sent {
                String::new()
            } else {
                "stdin receiver closed".to_string()
            },
        }))
    }

    async fn watch_task_list(
        &self,
        request: Request<WatchTaskListRequest>,
    ) -> Result<Response<Self::WatchTaskListStream>, Status> {
        let req = request.into_inner();
        let _user = self.authenticate(&req.session_token)?;

        if !req.daemon_instance_id.is_empty() {
            return Err(Status::failed_precondition(
                "WatchTaskList does not support remote daemon_instance_id in this version",
            ));
        }

        let (snapshot, mut rx) = self.registry.list_and_subscribe().await;
        let (tx, receiver) = tokio::sync::mpsc::channel(256);

        tokio::spawn(async move {
            // Emit snapshot events first.
            for handle in &snapshot {
                let event = TaskListEvent {
                    is_snapshot: true,
                    event: Some(task_list_event::Event::TaskAdded(handle_to_proto(handle))),
                };
                if tx.send(Ok(event)).await.is_err() {
                    return;
                }
            }

            // Stream live events until the client disconnects or the registry shuts down.
            loop {
                match rx.recv().await {
                    Ok(registry_event) => {
                        if tx
                            .send(Ok(registry_event_to_list_event(registry_event)))
                            .await
                            .is_err()
                        {
                            return;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        log::warn!("WatchTaskList: lagged by {n} events");
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                        return;
                    }
                }
            }
        });

        Ok(Response::new(ReceiverStream::new(receiver)))
    }
}
