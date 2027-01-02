//! A streamed start, run as a task of the daemon's registry.
//!
//! The task names itself to the caller first (`StartSessionEvent.started`), runs the start with its
//! cancellation token, and ends the stream with the start's result — or, when the task was
//! cancelled, with `CANCELLED`.
//!
//! A cancel that lands while a step past the clone is already running (a worktree being cut, an
//! agent being spawned) does not interrupt that step: the start finishes it, and the session it
//! created is then deleted — its agent stopped, its worktree and its directory removed — exactly as
//! a Delete would, and the branch the start cut for itself goes with it, before the stream ends
//! `CANCELLED`.
//!
//! TODO(start-cancel): kill an in-flight worktree cut instead of waiting it out —
//! `docs/dev/todo/2026-10-24-cancelled-start-waits-out-an-in-flight-worktree-cut.md`.

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_rpc::Status;
use tddy_service_interface::proto::session::start_session_event::Event as StartSessionEventKind;
use tddy_service_interface::proto::session::{
    StartSessionEvent, StartSessionRequest, StartSessionResponse, StartTaskStarted,
};
use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;
use tddy_task_api::api::{
    Retention, TaskBody, TaskContext, TaskLabels, TaskLog, TaskSpec, TaskStatus,
};
use tddy_task_handle::task_log::LogStream;
use tokio::sync::mpsc::UnboundedSender;

use crate::launch_ports::LaunchSessions;
use crate::start_keepalive::{
    with_activity_keepalive, STARTING_ACTIVITY, START_KEEPALIVE_INTERVAL,
};
use crate::start_task_log::{
    start_end_line, StartLogLine, StartLogRenderer, START_LABEL_AGENT, START_LABEL_DISPLAY_NAME,
    START_LABEL_ORCHESTRATOR_SESSION_ID, START_LABEL_OS_USER, START_LABEL_PROJECT_ID,
    START_LABEL_SESSION_TYPE, START_LABEL_TARGET,
};

/// The `kind` a start task is registered under.
pub const START_TASK_KIND: &str = "start_session";

/// How a streamed start's task is spawned: with a line log, kept past the default retention, and
/// labelled with who started what — empty request fields name no label.
pub(crate) fn start_task_spec(req: &StartSessionRequest, os_user: &str) -> TaskSpec {
    let mut labels = BTreeMap::new();
    let mut put = |key: &str, value: &str| {
        let value = value.trim();
        if !value.is_empty() {
            labels.insert(key.to_string(), value.to_string());
        }
    };
    put(START_LABEL_OS_USER, os_user);
    put(START_LABEL_PROJECT_ID, &req.project_id);
    put(START_LABEL_SESSION_TYPE, &req.session_type);
    put(START_LABEL_AGENT, &req.agent);
    put(START_LABEL_DISPLAY_NAME, &req.display_name);
    if let Ok(Some(target)) =
        crate::remote_agent_launch::session_target_of_proto(req.target.as_ref())
    {
        if let Some(suffix) = crate::launch_manifest::roster_host_id_suffix(&target) {
            put(START_LABEL_TARGET, suffix.trim_start_matches('/'));
        }
    }
    put(
        START_LABEL_ORCHESTRATOR_SESSION_ID,
        &req.orchestrator_session_id,
    );
    TaskSpec {
        kind: START_TASK_KIND.to_string(),
        labels: TaskLabels(labels),
        retention: Retention::Kept,
        with_log: true,
        ..Default::default()
    }
}

/// The host a start names in its first log line: its target's host, or this host.
fn start_host_label(req: &StartSessionRequest) -> String {
    crate::remote_agent_launch::session_target_of_proto(req.target.as_ref())
        .ok()
        .flatten()
        .and_then(|target| crate::launch_manifest::roster_host_id_suffix(&target))
        .map(|suffix| suffix.trim_start_matches('/').to_string())
        .unwrap_or_else(|| "this host".to_string())
}

/// One rendered line into the start's log, tagged when it carries a tag.
fn append_start_line(log: &TaskLog, line: &StartLogLine) {
    match &line.tag {
        Some(tag) => {
            log.append_tagged(line.stream, &line.text, tag.clone());
        }
        None => {
            log.append(line.stream, &line.text);
        }
    }
}

type StartEvents = UnboundedSender<Result<StartSessionEvent, Status>>;

/// One streamed start: what runs, and where its events go.
pub(crate) struct StartTask {
    pub(crate) service: LaunchSessions,
    pub(crate) req: StartSessionRequest,
    pub(crate) tx: StartEvents,
    pub(crate) daemon_instance_id: String,
}

#[async_trait]
impl TaskBody for StartTask {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        let StartTask {
            service,
            req,
            tx,
            daemon_instance_id,
        } = *self;
        // First, before any progress: the caller learns what to cancel before anything can be slow.
        let _ = tx.send(Ok(StartSessionEvent {
            event: Some(StartSessionEventKind::Started(StartTaskStarted {
                task_id: ctx.task_id().0,
                daemon_instance_id,
            })),
        }));
        let log: Option<Arc<TaskLog>> = ctx.log();
        if let Some(log) = &log {
            log.append(
                LogStream::Info,
                &format!(
                    "Starting {} in {} on {}",
                    req.session_type,
                    req.project_id,
                    start_host_label(&req)
                ),
            );
        }
        let cancel = ctx.cancel_token();
        let session_token = req.session_token.clone();
        let cut_project = project_a_start_may_cut_in(&req);
        let started = run_start(&service, req, &tx, &cancel, log.clone()).await;
        // How the log's last line reads, and what the task records: a start that created nothing
        // because its branch is taken still answers the conflict on its stream, but its task ends
        // failed — the branch, not the stream, is what a later listing reads.
        let mut stream_error: Option<Status> = None;
        let status = match &started {
            Ok(response) if cancel.is_cancelled() => {
                let undone =
                    undo_a_cancelled_start(&service, response, session_token, cut_project).await;
                if let Some(log) = &log {
                    append_start_line(log, &start_end_line(&Err(undone.clone())));
                }
                stream_error = Some(undone.clone());
                task_status_of(&Err(undone))
            }
            Ok(response) if response.branch_conflict.is_some() => {
                let end = start_end_line(&started);
                if let Some(log) = &log {
                    append_start_line(log, &end);
                }
                let _ = tx.send(Ok(StartSessionEvent {
                    event: Some(StartSessionEventKind::Result(response.clone())),
                }));
                let message = end
                    .tag
                    .as_ref()
                    .and_then(|tag| tag.attributes.get("error").cloned())
                    .unwrap_or_else(|| end.text.clone());
                TaskStatus::Failed { message }
            }
            Ok(response) => {
                if let Some(log) = &log {
                    append_start_line(log, &start_end_line(&started));
                }
                ctx.set_result(
                    serde_json::json!({ "session_id": response.session_id }).to_string(),
                );
                let _ = tx.send(Ok(StartSessionEvent {
                    event: Some(StartSessionEventKind::Result(response.clone())),
                }));
                TaskStatus::Completed { exit_code: Some(0) }
            }
            Err(status) => {
                if let Some(log) = &log {
                    append_start_line(log, &start_end_line(&started));
                }
                stream_error = Some(status.clone());
                task_status_of(&Err(status.clone()))
            }
        };
        // The terminal event goes out last: every progress event ahead of it was forwarded first.
        if let Some(status) = stream_error {
            let _ = tx.send(Err(status));
        }
        status
    }
}

/// What the registry records for a start that ended this way.
fn task_status_of(ended: &Result<(), Status>) -> TaskStatus {
    match ended {
        Ok(()) => TaskStatus::Completed { exit_code: Some(0) },
        Err(status) if status.code == tddy_rpc::Code::Cancelled => TaskStatus::Cancelled,
        Err(status) => TaskStatus::Failed {
            message: status.message.clone(),
        },
    }
}

/// The project a start cuts its branch in, when the request names one. A start on a client's own
/// checkout (`repo_path`) cuts no worktree, so it has no branch of its own to remove.
pub(crate) fn project_a_start_may_cut_in(req: &StartSessionRequest) -> Option<String> {
    let project_id = req.project_id.trim();
    (req.repo_path.trim().is_empty() && !project_id.is_empty()).then(|| project_id.to_string())
}

/// The start finished a step the cancel could not interrupt: delete the session it created, and the
/// branch it cut for itself, so a cancelled start leaves no session directory, worktree, agent or
/// branch behind. Returns the status the stream ends with — `CANCELLED`, unless the session or its
/// branch could not be removed, which the status names.
async fn undo_a_cancelled_start(
    service: &LaunchSessions,
    created: &StartSessionResponse,
    session_token: String,
    cut_project: Option<String>,
) -> Status {
    if created.session_id.is_empty() {
        return Status::cancelled(START_CANCELLED);
    }
    let os_user = match service.os_user_of_session_token(&session_token) {
        Ok(os_user) => os_user,
        Err(status) => {
            log::warn!(
                "StreamStartSession: the cancelled start's caller could not be resolved; its session {} is left in place: {status}",
                created.session_id
            );
            return Status::internal(format!(
                "start cancelled, but its caller could not be resolved, so its session {} was left in place: {}",
                created.session_id, status.message
            ));
        }
    };
    match remove_what_a_start_created(service, &os_user, created, &session_token, cut_project).await
    {
        Ok(()) => Status::cancelled(START_CANCELLED),
        Err(message) => {
            log::warn!("StreamStartSession: a cancelled start was not fully undone: {message}");
            not_fully_undone(&message)
        }
    }
}

/// What a cancelled start ends with when its undo failed, `message` naming what it left.
fn not_fully_undone(message: &str) -> Status {
    Status::internal(format!("start cancelled, but {message}"))
}

/// The undo of a start that was stopped, by its deadline or by its caller, and still answered with a
/// session ([`StartDeadline`](crate::start_deadline::StartDeadline) runs it): the session it created
/// and the branch it cut, removed as `os_user`, which an operator or Telegram start is keyed by — it
/// carries no session token to resolve them with. [`undo_a_cancelled_start`] runs the same
/// teardown ([`remove_what_a_start_created`]) once it has resolved its caller's token.
///
/// `session_token` is the start's own token, which the split codebase half and the agent clones are
/// deleted with (see [`LaunchSessions::delete_session_as`]). An operator start has none, and it
/// has no peer-held part to undo: `start_session_for_os_user` refuses every field that would
/// create one (`refuse_peer_held_parts`), so this undo never needs a peer delete.
///
/// # Errors
///
/// A failure names the session it left in place, in the words of a cancelled start.
pub(crate) async fn undo_a_stopped_start(
    service: &LaunchSessions,
    os_user: &str,
    created: &StartSessionResponse,
    session_token: &str,
    cut_project: Option<String>,
) -> Result<(), Status> {
    if created.session_id.is_empty() {
        return Ok(());
    }
    remove_what_a_start_created(service, os_user, created, session_token, cut_project)
        .await
        .map_err(|message| not_fully_undone(&message))
}

async fn remove_what_a_start_created(
    service: &LaunchSessions,
    os_user: &str,
    created: &StartSessionResponse,
    session_token: &str,
    cut_project: Option<String>,
) -> Result<(), String> {
    // The branch is named by the session's changeset, which goes with the session: read it first.
    let cut = match cut_project {
        None => None,
        Some(project_id) => service
            .branch_a_start_cut_as(os_user, &created.session_id, &project_id)
            .await
            .map_err(|status| {
                format!(
                    "its session {} was left in place, as the branch it cut could not be read: {}",
                    created.session_id, status.message
                )
            })?,
    };
    service
        .delete_session_as(os_user, &created.session_id, session_token)
        .await
        .map_err(|status| {
            format!(
                "its session {} could not be removed: {}",
                created.session_id, status.message
            )
        })?;
    let Some(cut) = cut else {
        return Ok(());
    };
    cut.delete().await.map_err(|message| {
        format!(
            "its session {} was removed, but the branch it cut ({}) could not be deleted: {message}",
            created.session_id, cut.branch
        )
    })
}

/// Run the start, forwarding its progress into `tx`, and return what it answered — the caller
/// decides whether that is sent as the result or undone. Each forwarded event is written to the
/// start's log first, so the log holds the stream's order.
async fn run_start(
    service: &LaunchSessions,
    req: StartSessionRequest,
    tx: &StartEvents,
    cancel: &tokio_util::sync::CancellationToken,
    log: Option<Arc<TaskLog>>,
) -> Result<StartSessionResponse, Status> {
    let (conn_progress_tx, mut conn_progress_rx) =
        tokio::sync::mpsc::unbounded_channel::<Result<StartSessionEvent, Status>>();
    let session_tx = tx.clone();
    // Progress travels through its own task, so progress reaches the client while the host is still
    // materializing, rather than all at once after the start completes.
    let forwarding = tokio::spawn(async move {
        let mut renderer = StartLogRenderer::new();
        while let Some(item) = conn_progress_rx.recv().await {
            if let (Ok(event), Some(log)) = (&item, &log) {
                for line in renderer.lines_for(event) {
                    append_start_line(log, &line);
                }
            }
            if session_tx.send(item).is_err() {
                break;
            }
        }
    });
    let sink = AttachmentProgressSink::streaming(conn_progress_tx);
    // Kept alive for the whole start, not only while a project is provisioned: a worktree cut or an
    // index build can be quiet for longer than the relay tolerates.
    let started = with_activity_keepalive(
        &sink,
        START_KEEPALIVE_INTERVAL,
        STARTING_ACTIVITY,
        service.start_session_core_cancellable(req, &sink, cancel),
    )
    .await;
    // Dropping the sink closes the channel the forwarding task drains, so the terminal event cannot
    // overtake a phase's end.
    drop(sink);
    if let Err(err) = forwarding.await {
        log::warn!(
            "StreamStartSession: the start's progress forwarding task ended abnormally: {err}"
        );
    }
    Ok(started?.into_inner())
}

/// The status a cancelled start ends with.
pub(crate) const START_CANCELLED: &str = "start cancelled";

/// Ends a start whose task was cancelled before its next step.
pub(crate) fn refuse_a_cancelled_start(
    cancel: &tokio_util::sync::CancellationToken,
) -> Result<(), Status> {
    if cancel.is_cancelled() {
        return Err(Status::cancelled(START_CANCELLED));
    }
    Ok(())
}
