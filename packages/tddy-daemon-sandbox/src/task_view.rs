use tddy_rpc::Status;
use tddy_service_interface::proto::tasks::{
    task_list_event, ChannelKindProto, LogStreamProto, TaskChannelInfo, TaskInfo, TaskListEvent,
    TaskLogLine, TaskLogTag, TaskOutputEvent, TaskStatusProto,
};
use tddy_task::{LogLine, LogStream, Retention, TaskState, MAX_READ_LINES};

pub(crate) fn task_status_to_proto(status: &tddy_task::TaskStatus) -> i32 {
    match status {
        tddy_task::TaskStatus::Pending => TaskStatusProto::TaskStatusPending as i32,
        tddy_task::TaskStatus::Running => TaskStatusProto::TaskStatusRunning as i32,
        tddy_task::TaskStatus::Completed { .. } => TaskStatusProto::TaskStatusCompleted as i32,
        tddy_task::TaskStatus::Failed { .. } => TaskStatusProto::TaskStatusFailed as i32,
        tddy_task::TaskStatus::Cancelled => TaskStatusProto::TaskStatusCancelled as i32,
    }
}

pub(crate) fn task_state_from_proto(value: i32) -> Option<TaskState> {
    match TaskStatusProto::try_from(value).ok()? {
        TaskStatusProto::TaskStatusPending => Some(TaskState::Pending),
        TaskStatusProto::TaskStatusRunning => Some(TaskState::Running),
        TaskStatusProto::TaskStatusCompleted => Some(TaskState::Completed),
        TaskStatusProto::TaskStatusFailed => Some(TaskState::Failed),
        TaskStatusProto::TaskStatusCancelled => Some(TaskState::Cancelled),
        _ => None,
    }
}

fn log_stream_to_proto(stream: LogStream) -> i32 {
    match stream {
        LogStream::Stdout => LogStreamProto::LogStreamStdout as i32,
        LogStream::Stderr => LogStreamProto::LogStreamStderr as i32,
        LogStream::Info => LogStreamProto::LogStreamInfo as i32,
    }
}

pub(crate) fn log_line_to_proto(line: &LogLine) -> TaskLogLine {
    TaskLogLine {
        offset: line.offset,
        unix_ms: line.unix_ms,
        stream: log_stream_to_proto(line.stream),
        text: line.text.clone(),
        tag: line.tag.as_ref().map(|tag| TaskLogTag {
            kind: tag.kind.clone(),
            attributes: tag
                .attributes
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect(),
        }),
    }
}

pub(crate) fn handle_to_proto(handle: &tddy_task::TaskHandle) -> TaskInfo {
    let status = handle.status();
    let exit_code = match &status {
        tddy_task::TaskStatus::Completed { exit_code } => exit_code.unwrap_or(0),
        _ => 0,
    };
    let error_message = match &status {
        tddy_task::TaskStatus::Failed { message } => message.clone(),
        _ => String::new(),
    };
    let channels = handle
        .channels()
        .iter()
        .map(|ch| TaskChannelInfo {
            channel_id: ch.channel_id.clone(),
            name: ch.name.clone(),
            kind: match ch.kind {
                tddy_task::ChannelKind::Stdout => ChannelKindProto::ChannelKindStdout as i32,
                tddy_task::ChannelKind::Stderr => ChannelKindProto::ChannelKindStderr as i32,
                tddy_task::ChannelKind::Combined => ChannelKindProto::ChannelKindCombined as i32,
                tddy_task::ChannelKind::Pty => ChannelKindProto::ChannelKindPty as i32,
                tddy_task::ChannelKind::Log => ChannelKindProto::ChannelKindLog as i32,
            },
            accepts_input: ch.accepts_input(),
        })
        .collect();
    let result_json = handle
        .result_json
        .lock()
        .unwrap()
        .clone()
        .unwrap_or_default();
    let labels = handle
        .labels()
        .0
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    TaskInfo {
        task_id: handle.id.0.clone(),
        kind: handle.kind.clone(),
        status: task_status_to_proto(&status),
        exit_code,
        error_message,
        created_unix_ms: handle.created_unix_ms,
        channels,
        result_json,
        session_id: handle.session_id.clone(),
        labels,
        finished_unix_ms: handle.finished_unix_ms().unwrap_or(0),
        log_next_offset: handle.log().map(|log| log.next_offset()).unwrap_or(0),
        kept: handle.retention() == Retention::Kept,
    }
}

pub(crate) fn registry_event_to_list_event(event: tddy_task::TaskRegistryEvent) -> TaskListEvent {
    match event {
        tddy_task::TaskRegistryEvent::Added(h) => TaskListEvent {
            is_snapshot: false,
            event: Some(task_list_event::Event::TaskAdded(handle_to_proto(&h))),
        },
        tddy_task::TaskRegistryEvent::Updated(h) => TaskListEvent {
            is_snapshot: false,
            event: Some(task_list_event::Event::TaskUpdated(handle_to_proto(&h))),
        },
        tddy_task::TaskRegistryEvent::Removed(id) => TaskListEvent {
            is_snapshot: false,
            event: Some(task_list_event::Event::TaskRemoved(id.0)),
        },
    }
}

/// A request field that matches every task when left empty.
pub(crate) fn non_empty(field: String) -> Option<String> {
    if field.is_empty() {
        None
    } else {
        Some(field)
    }
}

/// Follow a task's line log: replay the window `from_offset` asks for as `is_replay` log-line
/// events, then every live line, then the final status event as the byte path emits it.
///
/// The broadcast is subscribed before the replay is read, so no live line is missed; a line that
/// arrives while the replay is being sent (already inside it) is filtered by offset.
pub(crate) async fn follow_log(
    handle: std::sync::Arc<tddy_task::TaskHandle>,
    log: std::sync::Arc<tddy_task::TaskLog>,
    channel_id: String,
    from_offset: Option<u64>,
    tx: tokio::sync::mpsc::Sender<Result<TaskOutputEvent, Status>>,
) {
    let mut live_rx = log.subscribe();
    // Subscribe to status changes before the follow loop so a terminal transition that fires
    // while live_rx.recv() is blocking unblocks the select immediately.
    let mut status_rx = handle.status_watch();
    let mut next_offset = match replay_held_lines(&log, &channel_id, from_offset, &tx).await {
        Some(offset) => offset,
        None => return,
    };

    loop {
        let status = handle.status();
        if status.is_terminal() {
            send_final_status(&tx, &channel_id, &status).await;
            return;
        }
        tokio::select! {
            received = live_rx.recv() => {
                match received {
                    Ok(line) => {
                        if line.offset < next_offset {
                            // Already answered in the replay.
                            continue;
                        }
                        next_offset = line.offset + 1;
                        let event = TaskOutputEvent {
                            channel_id: channel_id.clone(),
                            data: vec![],
                            is_replay: false,
                            status: 0,
                            log_line: Some(log_line_to_proto(&line)),
                        };
                        if tx.send(Ok(event)).await.is_err() {
                            return;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        log::warn!(
                            "WatchTask: lagged by {n} log lines on channel {channel_id}"
                        );
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                        // The log is gone (its task evicted) — answer the last status and finish.
                        let terminal_status = handle.status();
                        send_final_status(&tx, &channel_id, &terminal_status).await;
                        return;
                    }
                }
            }
            _ = status_rx.changed() => {
                // Status changed — loop back to check is_terminal() at the top.
            }
        }
    }
}

/// Replay every line the log holds from `from_offset` as `is_replay` events — the contract is
/// `read(from_offset, ∞)` — paging at the read limit so a log longer than one page is answered
/// whole. Answers the offset live following resumes at, or `None` when the client went away.
async fn replay_held_lines(
    log: &std::sync::Arc<tddy_task::TaskLog>,
    channel_id: &str,
    from_offset: Option<u64>,
    tx: &tokio::sync::mpsc::Sender<Result<TaskOutputEvent, Status>>,
) -> Option<u64> {
    let mut replayed_to = from_offset.unwrap_or(0);
    loop {
        let page = log.read(replayed_to, MAX_READ_LINES);
        // A full page may have more lines behind it; an empty or short page has reached the log's
        // frontier — or, when the client asked to start past it, honours that request.
        let resume = page
            .lines
            .last()
            .map_or(page.next_offset.max(replayed_to), |last| last.offset + 1);
        for line in &page.lines {
            let event = TaskOutputEvent {
                channel_id: channel_id.to_string(),
                data: vec![],
                is_replay: true,
                status: 0,
                log_line: Some(log_line_to_proto(line)),
            };
            if tx.send(Ok(event)).await.is_err() {
                return None;
            }
        }
        replayed_to = resume;
        if page.lines.len() < MAX_READ_LINES {
            return Some(replayed_to);
        }
    }
}

async fn send_final_status(
    tx: &tokio::sync::mpsc::Sender<Result<TaskOutputEvent, Status>>,
    channel_id: &str,
    status: &tddy_task::TaskStatus,
) {
    let _ = tx
        .send(Ok(TaskOutputEvent {
            channel_id: channel_id.to_string(),
            data: vec![],
            is_replay: false,
            status: task_status_to_proto(status),
            log_line: None,
        }))
        .await;
}
