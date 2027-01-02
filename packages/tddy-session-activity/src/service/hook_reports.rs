//! The two **hook** reports' bodies: `ReportSessionStatus` and `ReportAgentActivity`, as inherent
//! methods the `ActivityService` trait impl in [`super::rpc`] delegates to.
//!
//! TODO(restructure-engine): moved by hand (the `#653` precedent), because `extract_method` is
//! refused inside an `#[async_trait]` impl and a trait impl cannot be split across files —
//! `docs/dev/todo/2026-10-19-restructure-extract-method-refused-under-async-trait.md`. Bodies are
//! byte-identical apart from taking the already-unwrapped request.

use crate::idle_transitions;
use crate::pending_question_notice::question_notice_for;
use crate::pending_question_record::pending_question_for_hook;
use crate::service::ActivityServiceImpl;
use crate::session_notifications::{
    notification_for_activity_status, notification_for_agent_tool_call,
    notification_for_idle_transition, notification_for_pending_question,
    notification_for_usage_limit,
};
use std::fmt::Display;
use std::path::{Path, PathBuf};
use tddy_changeset_api::api::agent_activity::{
    append_agent_activity_on, declared_paths, parse_activity_json, AgentActivityRecord,
    STATUS_COMPLETED, STATUS_ERROR, STATUS_RUNNING,
};
use tddy_changeset_api::api::pending_question::{
    clear_pending_question_on, read_pending_question_on, write_pending_question_on, PendingQuestion,
};
use tddy_changeset_api::api::session_metadata::{
    set_pending_elicitation_on, update_activity_status_on,
};
use tddy_coding_agent_specs_api::api::Capability;
use tddy_daemon_kernel_api::api::session_notification::SessionNotification;
use tddy_rpc::{Response, Status};
use tddy_service_interface::proto::activity::{
    ReportAgentActivityRequest, ReportAgentActivityResponse, ReportSessionStatusRequest,
    ReportSessionStatusResponse,
};
use tddy_session_activity_rules::hook_status::SessionActivityStatus;
use tddy_session_activity_rules::usage_limit::{classify_failure, StopFailureKind};
use tddy_session_worktree_head::read_head_commit_on;

/// The provenance label a hook row carries for a session that recorded no type of its
/// own: the label hook rows have always carried.
const UNTYPED_HOOK_SOURCE: &str = "claude-cli";

/// What a status report did to the question its session waits on, and so what it publishes.
enum PendingChange {
    /// A permission or a question was recorded under a new id: one notification carries it.
    Recorded(PendingQuestion),
    /// The question already pending is kept for the `Notification` that follows its prompt. The
    /// status notification for that prompt carries it, so the operator is told once.
    Kept(PendingQuestion),
    /// No structured question is involved: the status notification goes out as it always has.
    Plain,
}

impl PendingChange {
    /// What the report publishes: a recorded question is one notification of its own, a kept one
    /// rides on the status notification for its prompt, and anything else is the plain status.
    fn notification(
        &self,
        req: &ReportSessionStatusRequest,
        label: &str,
        product: &str,
        now: u64,
    ) -> Option<SessionNotification> {
        let status = || match usage_limit_reset(req) {
            Some(resets_at) => Some(notification_for_usage_limit(
                &req.session_id,
                &req.os_user,
                label,
                product,
                resets_at.as_deref(),
                now,
            )),
            None => notification_for_activity_status(
                &req.session_id,
                &req.os_user,
                label,
                product,
                &req.status,
                now,
            ),
        };
        match self {
            Self::Recorded(question) => Some(notification_for_pending_question(
                &req.session_id,
                &req.os_user,
                label,
                question,
                now,
            )),
            Self::Kept(question) => status().map(|notification| SessionNotification {
                question: Some(question_notice_for(question)),
                ..notification
            }),
            Self::Plain => status(),
        }
    }

    /// The id the hook is answered with: a newly recorded question's, else empty.
    fn recorded_request_id(self) -> String {
        match self {
            Self::Recorded(question) => question.request_id,
            Self::Kept(_) | Self::Plain => String::new(),
        }
    }
}

/// For a `UsageLimited` report, the reset time its `StopFailure` event gave (`Some(None)` when it
/// gave none); `None` for every other report (`#queue-truth` 8/12). The hook reports the status and
/// carries the event's fields; the daemon reads the time off them, as it reads a rotation's.
fn usage_limit_reset(req: &ReportSessionStatusRequest) -> Option<Option<String>> {
    if req.status != SessionActivityStatus::UsageLimited.as_wire() {
        return None;
    }
    match classify_failure(&req.hook_event_name, &req.hook_fields) {
        Some(StopFailureKind::UsageLimited { resets_at }) => Some(resets_at),
        _ => Some(None),
    }
}

/// The question a permission or `AskUserQuestion` report asks, under a new id — `None` for any
/// other report, and refused when its input is malformed.
fn question_asked_by(
    req: &ReportSessionStatusRequest,
    now: u64,
) -> Result<Option<PendingQuestion>, Status> {
    if req.status != SessionActivityStatus::WaitingForInput.as_wire() || req.tool_name.is_empty() {
        return Ok(None);
    }
    pending_question_for_hook(
        &req.tool_name,
        &req.tool_input_json,
        uuid::Uuid::new_v4().to_string(),
        now,
    )
    .map(Some)
}

/// Record, keep or clear the question a status report's session waits on, and mirror whether it
/// waits in `.session.yaml`.
///
/// - `asked` is the question a permission or `AskUserQuestion` report recorded: it replaces any
///   question before it.
/// - A `WaitingForInput` with no tool — the `Notification` that follows a prompt — keeps the
///   structured question still pending, and fills its text from the message only if it had none.
///   With no such question pending it records nothing: a session waiting for input has nothing to
///   answer, and a pending question is never written without a request id.
/// - Any other status clears the question, and so does a wait with no question to keep.
fn record_pending_question(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    req: &ReportSessionStatusRequest,
    asked: Option<PendingQuestion>,
) -> Result<PendingChange, Status> {
    if let Some(question) = asked {
        write_pending_question_on(fs, session_dir, &question).map_err(pending_question_failure)?;
        set_pending_elicitation(fs, session_dir, true)?;
        return Ok(PendingChange::Recorded(question));
    }

    let waiting = req.status == SessionActivityStatus::WaitingForInput.as_wire();
    if waiting {
        let pending =
            read_pending_question_on(fs, session_dir).map_err(pending_question_failure)?;
        if let Some(mut kept) = pending.filter(|question| !question.request_id.is_empty()) {
            if kept.question.is_empty() && !req.message.is_empty() {
                kept.question = req.message.clone();
                write_pending_question_on(fs, session_dir, &kept)
                    .map_err(pending_question_failure)?;
            }
            set_pending_elicitation(fs, session_dir, true)?;
            return Ok(PendingChange::Kept(kept));
        }
    }

    clear_pending_question_on(fs, session_dir).map_err(pending_question_failure)?;
    set_pending_elicitation(fs, session_dir, false)?;
    Ok(PendingChange::Plain)
}

fn pending_question_failure(e: impl Display) -> Status {
    Status::internal(format!("failed to record the pending question: {e}"))
}

fn set_pending_elicitation(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    pending: bool,
) -> Result<(), Status> {
    set_pending_elicitation_on(fs, session_dir, pending)
        .map_err(|e| Status::internal(format!("failed to record pending_elicitation: {e}")))
}

impl ActivityServiceImpl {
    /// The per-worktree agent hook reporting what its session is doing.
    ///
    /// Everything is validated before any IO, and the credential before any write: an unknown
    /// status or a bad `hook_token` must not be able to touch a session directory at all.
    pub(super) async fn report_session_status_impl(
        &self,
        req: ReportSessionStatusRequest,
    ) -> Result<Response<ReportSessionStatusResponse>, Status> {
        // The status string is checked before the path is resolved: an unknown status is a bad
        // request whatever session it names.
        SessionActivityStatus::from_wire(&req.status)
            .ok_or_else(|| Status::invalid_argument(format!("unknown status: {}", req.status)))?;

        let (sessions_base, session_dir) = self.hook_session_dir(&req.os_user, &req.session_id)?;
        let meta = self.hook_session(&session_dir)?;

        // A session whose agent declares `hooks` supports hook status reporting. Refused rather than
        // recorded for anything else: a status on a session type that never raises one would be a
        // row nothing keeps current — and refused *before* the credential, so a hook wired to the
        // wrong session is told that rather than that its token is bad. The same lookup names the
        // agent's product for the notification below.
        let session_type = meta.session_type.as_deref().unwrap_or("");
        let Some(spec) = self
            .agents
            .for_session_type(session_type)
            .filter(|spec| spec.has(Capability::Hooks))
        else {
            return Err(Status::failed_precondition(format!(
                "session_type {session_type:?} is not an agent session that declares hooks"
            )));
        };
        let product = spec.product().to_string();

        // A local-process string comparison: the token is a per-session secret written into the
        // hook command at worktree-prep time, and both ends are on this host.
        if meta.hook_token.as_deref().unwrap_or("") != req.hook_token {
            return Err(Status::permission_denied("invalid hook_token"));
        }

        // A question is built, and so refused if it is malformed, before anything is written.
        let now = tddy_daemon_kernel_api::api::now_unix_ms();
        let asked = question_asked_by(&req, now)?;

        update_activity_status_on(&*self.ports.fs, &session_dir, &req.status)
            .map_err(|e| Status::internal(format!("failed to update activity status: {}", e)))?;

        self.follow_conversation_rotation(&session_dir, &req)?;
        self.follow_reported_model(&session_dir, &req).await?;
        self.record_spoken_message(&session_dir, &req, spec.activity())?;
        // The hooks' end of a turn: the transcript's own end of the same turn closes the pairing
        // of the two sources' tool calls ([`super::transcript_lines`]).
        if spec.activity().followed_transcript().is_some()
            && req.status == SessionActivityStatus::Done.as_wire()
        {
            self.ports
                .activity
                .tool_turns()
                .hooks_turn_ended(&req.session_id, now);
        }

        // What the session waits on is kept next to the status that says it waits: a reader that is
        // not watching live (an orchestrator's `ReadSessionActivity`) sees the agent's question.
        let change = record_pending_question(&*self.ports.fs, &session_dir, &req, asked)?;

        log::debug!(
            target: "tddy_daemon::connection_service",
            "report_session_status: session={} status={}",
            req.session_id,
            req.status
        );

        // One publish, every interested subscriber: Telegram renders the attention-worthy ones,
        // and the notification stream carries all of them to the drawer's indicators. A subscriber
        // that fails is logged by the bus and never fails this hook (PRD NFR3).
        //
        // The notification names `req.os_user` as its owner — the same user whose sessions
        // directory the hook token was just checked against — so the stream can hand it to that
        // operator's clients and to no one else's. A recorded question is one notification of its
        // own; the status it came with is not published a second time.
        self.publish_for_session(&sessions_base, &req.session_id, |label| {
            change.notification(&req, label, &product, now)
        })
        .await;

        // The line a status crosses is read against the status the session held *before* this
        // report (`meta` was loaded ahead of the write), and published after the status
        // notification so a watch sees the turn's own event first.
        if let Some(crossed) =
            idle_transitions::transition(meta.activity_status.as_deref(), &req.status)
        {
            self.publish_for_session(&sessions_base, &req.session_id, |label| {
                Some(notification_for_idle_transition(
                    &req.session_id,
                    &req.os_user,
                    label,
                    crossed,
                    &req.status,
                    now,
                ))
            })
            .await;
        }

        Ok(Response::new(ReportSessionStatusResponse {
            ok: true,
            request_id: change.recorded_request_id(),
        }))
    }

    /// The per-worktree hook reporting one of its agent's tool calls, before and after it runs.
    pub(super) async fn report_agent_activity_impl(
        &self,
        req: ReportAgentActivityRequest,
    ) -> Result<Response<ReportAgentActivityResponse>, Status> {
        let (sessions_base, session_dir) = self.hook_session_dir(&req.os_user, &req.session_id)?;
        let meta = self.hook_session(&session_dir)?;
        // Validated before anything is read off the checkout or appended to the log: the token is a
        // per-session secret, and this path writes.
        if meta.hook_token.as_deref().unwrap_or("") != req.hook_token {
            return Err(Status::permission_denied("invalid hook_token"));
        }

        // AC1/AC2 of `docs/ft/daemon/session-worktree-sync.md`: the record names the commit it was
        // made against and the paths it declared, so a consumer holding a patch can place it. The
        // HEAD is read from the filesystem rather than by spawning `git rev-parse` — an agent makes
        // a great many tool calls, and a subprocess on each would be paid on every one of them.
        //
        // A session with no checkout on this host stamps neither: `read_head_commit` returns an
        // empty string when HEAD cannot be resolved, and a path has nothing to be relative to. That
        // is the honest answer AC1 asks for, and the reason no sha is invented in its place.
        let worktree_root = meta.repo_path.as_deref().map(PathBuf::from);
        let head_commit = worktree_root
            .as_deref()
            .map(|root| read_head_commit_on(&*self.ports.fs, root))
            .unwrap_or_default();
        let input = parse_activity_json(&req.input_json);
        let changed_paths = worktree_root
            .as_deref()
            .map(|root| declared_paths(&req.tool_name, &input, root))
            .unwrap_or_default();

        // The provenance the rows carry: the session's own type names the agent that
        // reported them — its tool calls are its agent's, not another's. Derived from
        // the recorded value, never matched against an agent's name. A session that
        // recorded no type keeps the label hook rows have always carried.
        let source = meta
            .session_type
            .clone()
            .unwrap_or_else(|| UNTYPED_HOOK_SOURCE.to_string());
        // An agent whose transcript is followed has its two reports of one call paired
        // ([`super::transcript_lines`]); one whose spec reads tool calls from that transcript too
        // has a call the transcript reported first keep the transcript's id, so its rows merge.
        let activity = self
            .agents
            .for_session_type(meta.session_type.as_deref().unwrap_or(""))
            .map(|spec| spec.activity().clone())
            .unwrap_or_default();
        let pairs_with_transcript = activity.followed_transcript().is_some();
        let adopts_transcript_ids = pairs_with_transcript && activity.tool_calls.reads_transcript();
        // An agent's id for a call is a key of the log: Cursor's embed a newline.
        let tool_use_id = super::transcript_lines::sanitized_call_id(&req.tool_use_id);

        let record = match req.event.as_str() {
            "PreToolUse" => {
                // A tool call started. A report naming the agent's id for the call (Cursor's
                // `tool_use_id`) pairs by that id: it IS the call_id, so the pre and post
                // match by construction — across interleaved calls and across a daemon
                // restart alike. Without one (Claude Code sends none), mint a call_id and
                // remember it so the paired PostToolUse can reuse it.
                let mut call_id = if tool_use_id.is_empty() {
                    let minted = uuid::Uuid::new_v4().to_string();
                    self.ports.activity.push_pending(&req.session_id, &minted);
                    minted
                } else {
                    tool_use_id.clone()
                };
                let started_unix_ms = tddy_daemon_kernel_api::api::now_unix_ms();
                if pairs_with_transcript {
                    let paired = self.ports.activity.tool_turns().saw(
                        &req.session_id,
                        tddy_daemon_kernel_api::api::agent_activity::ToolCallSource::Hooks,
                        tddy_daemon_kernel_api::api::agent_activity::SeenToolCall {
                            tool_name: req.tool_name.clone(),
                            call_id: call_id.clone(),
                            started_unix_ms,
                        },
                    );
                    if let Some(transcript_call) = paired.filter(|_| adopts_transcript_ids) {
                        call_id = transcript_call.call_id;
                    }
                }
                AgentActivityRecord {
                    call_id,
                    tool_name: req.tool_name,
                    input,
                    status: STATUS_RUNNING.to_string(),
                    result: serde_json::Value::Null,
                    error_message: String::new(),
                    started_unix_ms,
                    completed_unix_ms: 0,
                    source,
                    head_commit,
                    // The tick that covers this call has not been measured yet; the poll loop
                    // attributes it when it runs. `NO_TICK` is the wire's "no tick has covered it
                    // yet", which a session's first real tick is distinguishable from — see
                    // [`crate::next_tick`].
                    activity_seq: crate::NO_TICK,
                    changed_paths,
                }
            }
            "PostToolUse" => {
                // The tool call finished: a named call pairs by its own id, as its pre did;
                // otherwise pair with the most-recent pending call_id (fresh id when none is
                // outstanding, e.g. a hook restart), and append the terminal row.
                let call_id = if tool_use_id.is_empty() {
                    self.ports
                        .activity
                        .pop_pending(&req.session_id)
                        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string())
                } else if adopts_transcript_ids {
                    self.ports
                        .activity
                        .tool_turns()
                        .adopted_id(&req.session_id, &tool_use_id)
                        .unwrap_or(tool_use_id)
                } else {
                    tool_use_id
                };
                let status = if req.is_error {
                    STATUS_ERROR
                } else {
                    STATUS_COMPLETED
                };
                AgentActivityRecord {
                    call_id,
                    tool_name: req.tool_name,
                    input,
                    status: status.to_string(),
                    result: parse_activity_json(&req.result_json),
                    error_message: req.error_message,
                    started_unix_ms: 0,
                    completed_unix_ms: tddy_daemon_kernel_api::api::now_unix_ms(),
                    source,
                    head_commit,
                    // As on the `running` row: the covering tick is the poll loop's to attribute.
                    activity_seq: crate::NO_TICK,
                    changed_paths,
                }
            }
            other => {
                return Err(Status::invalid_argument(format!(
                    "unknown event: {other} (expected PreToolUse or PostToolUse)"
                )));
            }
        };

        // The durable log is the source of truth; a write failure must not fail the hook call.
        if let Err(e) = append_agent_activity_on(&*self.ports.fs, &session_dir, &record) {
            log::warn!(
                target: "tddy_daemon::connection_service",
                "agent_activity: failed to persist {} for session {}: {}",
                req.event,
                req.session_id,
                e
            );
        }
        // The agent's own tool loop is the other thing that means "this session is working", and
        // the only one a cursor-cli or tool session reports at all. Owned by `req.os_user`, as at
        // the activity-status site above: the notification stream relays it to that operator only.
        //
        // The `activity` notice rides on the call's **end** alone, and only while some watch or
        // follow interest asks for `activity` on this session — that is what makes the project
        // log record the call, so an unwatched session's calls evict nothing from any window.
        // One event per call: the `PreToolUse` notification above raises none.
        let activity = if req.event == "PostToolUse" {
            let notice =
                tddy_changeset_format::agent_activity::ActivityItemNotice::of_record(&record);
            match notice {
                Some(notice)
                    if self
                        .activity_is_watched(&req.os_user, &meta.project_id, &req.session_id)
                        .await =>
                {
                    Some(notice)
                }
                _ => None,
            }
        } else {
            None
        };
        let tool_name = record.tool_name.clone();
        self.publish_for_session(&sessions_base, &req.session_id, |label| {
            Some(notification_for_agent_tool_call(
                &req.session_id,
                &req.os_user,
                label,
                &tool_name,
                activity,
                tddy_daemon_kernel_api::api::now_unix_ms(),
            ))
        })
        .await;
        self.ports.activity.publish(&req.session_id, record);
        // The record is **not** broadcast into the session room from here, deliberately.
        //
        // A record announced at this point names a tick nothing has measured yet: its
        // `activity_seq` is still `NO_TICK` and the delta covering its files is produced by the
        // next poll tick, so a participant that reacted to it and asked for the call's delta would
        // be told `UnknownCall` — an announcement that arrives before the thing it announces.
        //
        // The poll loop is the single broadcaster instead, tailing `agent-activity.jsonl`, which is
        // also what makes cursor-cli and tool sessions visible: their agents never call this RPC at
        // all, and a room fed only from here would carry claude-cli activity and nothing else.
        Ok(Response::new(ReportAgentActivityResponse { ok: true }))
    }
}
