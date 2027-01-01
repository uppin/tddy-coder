//! The four live relays `activity.ActivityService`'s streaming methods hand back, and the frame
//! shapes they produce.
//!
//! Moved out of `tddy-daemon`'s `connection_service` by `#unbundle` node 7 with the handlers that
//! spawn them. Each one reads a [`tddy_daemon_kernel::AgentActivityHub`] or a
//! [`crate::session_notifications::SessionNotificationBus`] receiver and writes frames into an
//! mpsc channel until the client hangs up — so the relay, not the handler, is what owns a
//! subscription's whole life, and all four lose the daemon nothing by living here: none of them
//! touches a peer, a room or a config.

use std::collections::{HashMap, HashSet, VecDeque};

use prost::Message as _;
use tddy_changeset_api::api::agent_activity::AgentActivityRecord;
use tddy_service_acp::proto::AcpAgentMessage;
use tddy_service_interface::proto::activity::{
    AcpReplayFrame, AgentActivityRecord as ProtoAgentActivityRecord,
    NotificationLevel as ProtoNotificationLevel, PassphraseKind as ProtoPassphraseKind,
    PassphraseNotice as ProtoPassphraseNotice, PassphraseOperation as ProtoPassphraseOperation,
    QuestionNotice as ProtoQuestionNotice, QuestionNoticeItem as ProtoQuestionNoticeItem,
    QuestionNoticeOption as ProtoQuestionNoticeOption, SessionEndNotice as ProtoSessionEndNotice,
    SessionNotificationEvent, SessionNotificationKind as ProtoSessionNotificationKind,
    SessionNotificationSource as ProtoSessionNotificationSource,
};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::broadcast::Receiver;
use tokio::sync::mpsc::UnboundedSender;

use tddy_accounts_api::api::VaultOperation;
use tddy_daemon_kernel_api::api::session_notification::{
    NotificationLevel, PassphraseKind, PassphraseNotice, QuestionNotice,
};
use tddy_ssh_key_api::api::KeyOperation;

use tddy_daemon_kernel_api::api::session_notification::{
    SessionNotification, SessionNotificationKind, SessionNotificationSource,
};

/// One session notification on the wire.
///
/// [`SessionNotification::os_user`] is dropped here rather than carried: it is what decides
/// *whether* a client is shown the event at all (see [`relay_session_notifications`]), and the
/// drawer has no use for it. Putting an authorization fact on the wire would only tell a browser
/// something about the host's other operators that it has no reason to know.
#[must_use]
pub fn session_notification_event(notification: SessionNotification) -> SessionNotificationEvent {
    let agent = notification.agent.as_ref();
    let question = notification.question.as_ref().map(proto_question_notice);
    SessionNotificationEvent {
        session_id: notification.session_id,
        label: notification.label,
        kind: match notification.kind {
            SessionNotificationKind::Activity => ProtoSessionNotificationKind::Activity,
            SessionNotificationKind::AttentionRequired => {
                ProtoSessionNotificationKind::AttentionRequired
            }
        } as i32,
        source: match notification.source {
            SessionNotificationSource::ActivityStatus => {
                ProtoSessionNotificationSource::ActivityStatus
            }
            SessionNotificationSource::AgentToolCall => {
                ProtoSessionNotificationSource::AgentToolCall
            }
            SessionNotificationSource::Presenter => ProtoSessionNotificationSource::Presenter,
            SessionNotificationSource::Agent => ProtoSessionNotificationSource::Agent,
            SessionNotificationSource::PendingQuestion => {
                ProtoSessionNotificationSource::PendingQuestion
            }
            SessionNotificationSource::SessionEnded => ProtoSessionNotificationSource::SessionEnded,
            SessionNotificationSource::PendingPassphrase => {
                ProtoSessionNotificationSource::PendingPassphrase
            }
            SessionNotificationSource::AgentCaptured => {
                ProtoSessionNotificationSource::AgentCaptured
            }
            // A message has no wire form: the relay never sends one (`#activity-wake` 5/5).
            SessionNotificationSource::Message => ProtoSessionNotificationSource::Unspecified,
            // Nor has a trunk commit: it is the orchestrator's own activity (`#orchestra` 5/9).
            SessionNotificationSource::TrunkCommit => ProtoSessionNotificationSource::Unspecified,
            // Nor has a work-queue move: it is its owner's own activity (`#workqueue` 8/14).
            SessionNotificationSource::WorkQueue => ProtoSessionNotificationSource::Unspecified,
            SessionNotificationSource::GithubPr => ProtoSessionNotificationSource::Unspecified,
            SessionNotificationSource::CodebaseConnection
            | SessionNotificationSource::HookRelay
            | SessionNotificationSource::Host
            | SessionNotificationSource::BecameIdle
            | SessionNotificationSource::BecameActive => {
                ProtoSessionNotificationSource::Unspecified
            }
        } as i32,
        text: notification.text,
        at_unix_ms: notification.at_unix_ms,
        title: agent.map(|a| a.title.clone()).unwrap_or_default(),
        body_markdown: agent.map(|a| a.body_markdown.clone()).unwrap_or_default(),
        level: agent.map_or(ProtoNotificationLevel::Unspecified, |a| {
            proto_level(a.level)
        }) as i32,
        sound: agent.is_some_and(|a| a.sound),
        link: agent.map(|a| a.link.clone()).unwrap_or_default(),
        question,
        ended: notification.ended.map(|ended| ProtoSessionEndNotice {
            outcome: ended.outcome,
            exit_code: ended.exit_code,
        }),
        passphrase: notification
            .passphrase
            .as_ref()
            .map(proto_passphrase_notice),
    }
}

/// A pending key passphrase on the wire: a field-for-field copy of the kernel's notice. A
/// vault prompt's notice reports its vault operation: no key operation applies to one.
fn proto_passphrase_notice(notice: &PassphraseNotice) -> ProtoPassphraseNotice {
    ProtoPassphraseNotice {
        daemon_instance_id: notice.daemon_instance_id.clone(),
        prompt_id: notice.prompt_id.clone(),
        operation: match notice.kind {
            PassphraseKind::CredentialVault => {
                proto_vault_passphrase_operation(notice.vault_operation)
            }
            PassphraseKind::SshKey => proto_passphrase_operation(notice.operation),
        } as i32,
        expires_at_unix_ms: notice.expires_at_unix_ms,
        resolved: notice.resolved,
        kind: match notice.kind {
            PassphraseKind::SshKey => ProtoPassphraseKind::SshKey,
            PassphraseKind::CredentialVault => ProtoPassphraseKind::CredentialVault,
        } as i32,
    }
}

/// What a vault prompt waits on, on the wire. A vault prompt raised before the notice carried
/// the operation reports the session start, as it always did.
fn proto_vault_passphrase_operation(operation: Option<VaultOperation>) -> ProtoPassphraseOperation {
    match operation {
        None | Some(VaultOperation::SessionStart) => ProtoPassphraseOperation::VaultSessionStart,
        Some(VaultOperation::AgentGithub) => ProtoPassphraseOperation::VaultAgentGithub,
        Some(VaultOperation::WorkItemGit) => ProtoPassphraseOperation::VaultWorkItemGit,
        Some(VaultOperation::WorkQueue) => ProtoPassphraseOperation::VaultWorkQueue,
        Some(VaultOperation::Resume) => ProtoPassphraseOperation::VaultResume,
    }
}

fn proto_passphrase_operation(operation: KeyOperation) -> ProtoPassphraseOperation {
    match operation {
        KeyOperation::Clone => ProtoPassphraseOperation::Clone,
        KeyOperation::Fetch => ProtoPassphraseOperation::Fetch,
        KeyOperation::Push => ProtoPassphraseOperation::Push,
        KeyOperation::WorktreeSync => ProtoPassphraseOperation::WorktreeSync,
        KeyOperation::AddProject => ProtoPassphraseOperation::AddProject,
        KeyOperation::AgentGit => ProtoPassphraseOperation::AgentGit,
        KeyOperation::TargetConnection => ProtoPassphraseOperation::TargetConnection,
    }
}

/// What a session is asking, on the wire: a field-for-field copy of the kernel's notice.
fn proto_question_notice(question: &QuestionNotice) -> ProtoQuestionNotice {
    ProtoQuestionNotice {
        request_id: question.request_id.clone(),
        kind: question.kind.clone(),
        tool_name: question.tool_name.clone(),
        summary: question.summary.clone(),
        questions: question
            .questions
            .iter()
            .map(|item| ProtoQuestionNoticeItem {
                header: item.header.clone(),
                question: item.question.clone(),
                options: item
                    .options
                    .iter()
                    .map(|option| ProtoQuestionNoticeOption {
                        label: option.label.clone(),
                        description: option.description.clone(),
                    })
                    .collect(),
                multi_select: item.multi_select,
            })
            .collect(),
    }
}

fn proto_level(level: NotificationLevel) -> ProtoNotificationLevel {
    match level {
        NotificationLevel::Info => ProtoNotificationLevel::Info,
        NotificationLevel::Success => ProtoNotificationLevel::Success,
        NotificationLevel::Warning => ProtoNotificationLevel::Warning,
        NotificationLevel::Error => ProtoNotificationLevel::Error,
    }
}

/// Relay task for `StreamSessionNotifications`: forwards `os_user`'s session notifications to one
/// client until it disconnects. A client that falls behind the channel's capacity loses its oldest
/// events (`Lagged`) and keeps its stream: the newest notification is the one an indicator is
/// derived from, so dropping the stream over a stale one would cost more than the gap.
///
/// The bus is daemon-wide — one channel carries every session on the host, which is what lets a
/// drawer of any size pay for a single subscription (PRD NFR1). Scoping to one operator is
/// therefore this relay's job: without it, a daemon serving several users would hand each of them
/// the others' session ids, repository names and operator-facing text.
pub async fn relay_session_notifications(
    mut broadcast_rx: Receiver<SessionNotification>,
    tx: UnboundedSender<SessionNotificationEvent>,
    os_user: String,
) {
    loop {
        match broadcast_rx.recv().await {
            Ok(notification) => {
                // Delivered only on a positive match of a named owner. A notification that names
                // no owner is not a notification for everybody — it is one whose owner could not
                // be established, and the safe answer to that is to deliver it to no one.
                if notification.os_user.is_empty() || notification.os_user != os_user {
                    continue;
                }
                // A message between sessions is for its recipient's inbox, not the drawer
                // (`#activity-wake` 5/5); a trunk commit is its orchestrator's own (`#orchestra` 5/9).
                if !notification.source.reaches_the_operator() {
                    continue;
                }
                if tx.send(session_notification_event(notification)).is_err() {
                    break;
                }
            }
            Err(RecvError::Lagged(missed)) => {
                log::debug!(
                    target: "tddy_daemon::session_notifications",
                    "a notification stream client fell behind and missed {missed} event(s)"
                );
            }
            Err(RecvError::Closed) => break,
        }
    }
}

/// Relay task for `StreamSessionActivity`: forwards live agent-activity records for one session
/// (the broadcast is already session-scoped) from the hub into `tx` until the client disconnects.
pub async fn relay_agent_activity(
    mut broadcast_rx: Receiver<AgentActivityRecord>,
    tx: UnboundedSender<ProtoAgentActivityRecord>,
) {
    loop {
        match broadcast_rx.recv().await {
            Ok(record) => {
                if tx
                    .send(
                        tddy_service_interface::proto::activity::AgentActivityRecord::from(record),
                    )
                    .is_err()
                {
                    break;
                }
            }
            Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => break,
        }
    }
}

/// Wrap one ACP frame in the [`AcpReplayFrame`] envelope, encoding the inner `AcpAgentMessage` to
/// its protobuf bytes and stamping its absolute transcript position.
///
/// `seq` is the frame's 0-based index in the session's *resolved* transcript
/// ([`tddy_service_replay::acp_replay::read_session_transcript`]) — the same list
/// [`tddy_service_replay::acp_replay::page_before`] indexes, so the reverse cursor a client reads off a
/// frame addresses the same position the pager does.
#[must_use]
pub fn acp_replay_frame(frame: &AcpAgentMessage, seq: u64) -> AcpReplayFrame {
    AcpReplayFrame {
        acp_agent_message: tddy_service_replay::acp_replay::strip_tool_body(frame).encode_to_vec(),
        // A transcript frame carries no count; the count-first mode sets this instead.
        activity_count: 0,
        seq,
    }
}

/// The absolute 0-based position of every tool call in a resolved transcript, keyed by
/// `tool_call_id`.
///
/// Seeds [`relay_acp_replay`]'s live numbering: when a call whose `running` record is already in
/// the snapshot reports its terminal record, that record refines the snapshot entry and so must
/// carry the snapshot's position for it — not a fresh position at the tail.
#[must_use]
pub fn seq_by_tool_call(frames: &[AcpAgentMessage]) -> HashMap<String, u64> {
    frames
        .iter()
        .enumerate()
        .filter_map(|(index, frame)| {
            tddy_service_replay::acp_replay::tool_call_id_of(frame)
                .map(|id| (id.to_string(), index as u64))
        })
        .collect()
}

/// Relay task for `StreamAcpReplay`: forwards live agent-activity records for one session (the
/// broadcast is already session-scoped) as enriched ACP `tool_call` replay frames, merged with the
/// message frames (a claude-cli session's prompt and reply) published beside them, into `tx` until
/// the client disconnects.
///
/// `next_seq` is the resolved transcript's length at subscribe time, so the live tail continues the
/// snapshot's numbering and a frame delivered live carries the position a later re-read would give
/// it.
///
/// A tool call broadcasts twice — its `running` record then its terminal one — but the two coalesce
/// into a *single* resolved transcript entry, so the refinement must land on the position its first
/// record was given instead of consuming one of its own. `seq_by_tool_call` remembers that mapping
/// and is pre-seeded from the snapshot ([`seq_by_tool_call`]), so a call straddling the subscribe
/// boundary refines the entry the snapshot already placed.
pub async fn relay_acp_replay(
    mut records_rx: Receiver<AgentActivityRecord>,
    mut frames_rx: Receiver<AcpAgentMessage>,
    tx: UnboundedSender<AcpReplayFrame>,
    mut next_seq: u64,
    mut seq_by_tool_call: HashMap<String, u64>,
) {
    loop {
        // Wait for either feed, then take everything both already hold, and merge the two by
        // recorded timestamp — the order a later re-read gives them — rather than by which receiver
        // the scheduler polled first. A message frame wins a tie, as it does in
        // `read_session_transcript`. Each feed keeps its own order: the hub's records are numbered
        // in the order they were published (a refinement after the call it refines, the next call
        // after both), whatever their timestamps say.
        let mut records: VecDeque<(i64, AcpAgentMessage)> = VecDeque::new();
        let mut messages: VecDeque<(i64, AcpAgentMessage)> = VecDeque::new();
        tokio::select! {
            received = records_rx.recv() => match received {
                Ok(record) => records.push_back(record_entry(&record)),
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => break,
            },
            received = frames_rx.recv() => match received {
                Ok(frame) => messages.push_back(frame_entry(frame)),
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => break,
            },
        }
        while let Ok(record) = records_rx.try_recv() {
            records.push_back(record_entry(&record));
        }
        while let Ok(frame) = frames_rx.try_recv() {
            messages.push_back(frame_entry(frame));
        }
        let batch = merge_by_timestamp(records, messages);

        for frame in batch {
            let seq = match tddy_service_replay::acp_replay::tool_call_id_of(&frame) {
                Some(id) => *seq_by_tool_call.entry(id.to_string()).or_insert_with(|| {
                    let seq = next_seq;
                    next_seq += 1;
                    seq
                }),
                None => {
                    let seq = next_seq;
                    next_seq += 1;
                    seq
                }
            };
            if tx.send(acp_replay_frame(&frame, seq)).is_err() {
                return;
            }
        }
    }
}

/// A hub record as a batch entry: its replay frame and the time it was recorded.
fn record_entry(record: &AgentActivityRecord) -> (i64, AcpAgentMessage) {
    let frame = tddy_service_replay::acp_replay::frame_for_agent_activity(record);
    (
        tddy_service_replay::acp_replay::frame_timestamp(&frame),
        frame,
    )
}

/// A published message frame as a batch entry.
fn frame_entry(frame: AcpAgentMessage) -> (i64, AcpAgentMessage) {
    (
        tddy_service_replay::acp_replay::frame_timestamp(&frame),
        frame,
    )
}

/// Merge the records and the message frames that arrived together, each kept in its own order: a
/// message goes ahead of the next record when it was recorded no later than that record.
fn merge_by_timestamp(
    mut records: VecDeque<(i64, AcpAgentMessage)>,
    mut messages: VecDeque<(i64, AcpAgentMessage)>,
) -> Vec<AcpAgentMessage> {
    let mut merged = Vec::with_capacity(records.len() + messages.len());
    loop {
        let message_first = match (messages.front(), records.front()) {
            (Some((message_at, _)), Some((record_at, _))) => message_at <= record_at,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => return merged,
        };
        let next = if message_first {
            messages.pop_front()
        } else {
            records.pop_front()
        };
        merged.extend(next.map(|(_, frame)| frame));
    }
}

/// Count-only relay task for `StreamAcpReplay`'s `CountThenLive` mode: each **newly-seen** tool
/// call published to the session hub bumps `count` by one and emits a fresh count-only
/// [`AcpReplayFrame`] (no transcript payload) into `tx`, until the client disconnects. A call's
/// `running` and terminal records share a `call_id` and so count once (matching the coalesced rows
/// the pane renders); `seen_ids` is pre-seeded with the snapshot's ids so a call straddling the
/// subscribe boundary is not double-counted. This is the cheap feed that drives the overlay's
/// activity badge before the full pane is opened.
pub async fn relay_acp_replay_count(
    mut broadcast_rx: Receiver<AgentActivityRecord>,
    tx: UnboundedSender<AcpReplayFrame>,
    mut count: u64,
    mut seen_ids: HashSet<String>,
) {
    loop {
        match broadcast_rx.recv().await {
            Ok(record) => {
                if !seen_ids.insert(record.call_id) {
                    // A record for a call already counted (its terminal row, or a snapshot
                    // straddler).
                    continue;
                }
                count += 1;
                if tx
                    .send(AcpReplayFrame {
                        acp_agent_message: Vec::new(),
                        activity_count: count,
                        // A count frame carries no transcript payload, so it has no position.
                        seq: 0,
                    })
                    .is_err()
                {
                    break;
                }
            }
            Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => break,
        }
    }
}
