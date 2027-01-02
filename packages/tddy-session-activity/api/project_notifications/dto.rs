use crate::api::project_notifications::ProjectNotificationRecord;
use serde::{Deserialize, Serialize};
use tddy_daemon_kernel_api::api::session_notification::{
    AgentNotification, NotificationLevel, QuestionNotice, QuestionNoticeItem, QuestionNoticeOption,
    SessionEndNotice, SessionMessage, SessionNotificationKind, SessionNotificationSource,
};

/// A [`ProjectNotificationRecord`] as JSON.
#[derive(Serialize, Deserialize)]
pub struct RecordDto {
    seq: u64,
    session_id: String,
    label: String,
    kind: KindDto,
    source: SourceDto,
    text: String,
    agent: Option<AgentDto>,
    question: Option<QuestionDto>,
    /// Absent from every record but a session-ended one, and from a line written before records
    /// carried how a session ended (`#activity-wake` 1/3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ended: Option<EndedDto>,
    /// Absent from every record but an activity-status one, and from a line written before
    /// records carried the status they were raised for (`#activity-wake` 2/3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    activity_status: Option<String>,
    at_unix_ms: u64,
    /// Absent from a line written before records named their orchestrator (`#orchestrators`
    /// 4/11), and from a record of a session no orchestrator started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    orchestrator_session_id: Option<String>,
    /// Absent from every record but a `message` one, and from a line written before records
    /// carried what one session sent another (`#activity-wake` 5/5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    message: Option<MessageDto>,
    /// The host the record's session runs on, for a record relayed from another host (n5); absent
    /// for one of this host's own sessions — the emitters that answer it name this host then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    daemon_instance_id: Option<String>,
    /// The record's `seq` on [`Self::daemon_instance_id`], for a relayed record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    origin_seq: Option<u64>,
    /// On a relay gap: how many of the origin host's records were evicted there before they could
    /// be relayed. Zero, and absent, on every other record.
    #[serde(default, skip_serializing_if = "is_zero")]
    relay_lost: u64,
    /// The tool call that ended, for an `AgentToolCall` record a watch asked for; absent from
    /// every record but those, and from a line written before records carried it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    activity: Option<ActivityNoticeDto>,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// A [`SessionMessage`] as JSON.
#[derive(Serialize, Deserialize)]
struct MessageDto {
    to_session_id: String,
    message_id: String,
    /// Absent from a message that replies to nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reply_to: Option<String>,
    text: String,
    /// Absent for a recipient on the sender's host.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    to_daemon_instance_id: Option<String>,
}

/// A tool call that ended, as a record carries it — the field-for-field JSON mirror of
/// `tddy_changeset_format::agent_activity::ActivityItemNotice` the log keeps, so a record survives
/// replay and a relay unchanged.
#[derive(Serialize, Deserialize)]
struct ActivityNoticeDto {
    call_id: String,
    tool_name: String,
    status: ActivityStatusDto,
    input: String,
    output: String,
    truncated: bool,
    changed_paths: Vec<String>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ActivityStatusDto {
    Completed,
    Error,
}

impl From<&tddy_changeset_api::api::agent_activity::ActivityItemNotice> for ActivityNoticeDto {
    fn from(notice: &tddy_changeset_api::api::agent_activity::ActivityItemNotice) -> Self {
        Self {
            call_id: notice.call_id.clone(),
            tool_name: notice.tool_name.clone(),
            status: match notice.status {
                tddy_changeset_api::api::agent_activity::ActivityStatus::Completed => {
                    ActivityStatusDto::Completed
                }
                tddy_changeset_api::api::agent_activity::ActivityStatus::Error => {
                    ActivityStatusDto::Error
                }
            },
            input: notice.input.clone(),
            output: notice.output.clone(),
            truncated: notice.truncated,
            changed_paths: notice.changed_paths.clone(),
        }
    }
}

impl From<ActivityNoticeDto> for tddy_changeset_api::api::agent_activity::ActivityItemNotice {
    fn from(dto: ActivityNoticeDto) -> Self {
        Self {
            call_id: dto.call_id,
            tool_name: dto.tool_name,
            status: match dto.status {
                ActivityStatusDto::Completed => {
                    tddy_changeset_api::api::agent_activity::ActivityStatus::Completed
                }
                ActivityStatusDto::Error => {
                    tddy_changeset_api::api::agent_activity::ActivityStatus::Error
                }
            },
            input: dto.input,
            output: dto.output,
            truncated: dto.truncated,
            changed_paths: dto.changed_paths,
        }
    }
}

impl From<&SessionMessage> for MessageDto {
    fn from(message: &SessionMessage) -> Self {
        Self {
            to_session_id: message.to_session_id.clone(),
            message_id: message.message_id.clone(),
            reply_to: message.reply_to.clone(),
            text: message.text.clone(),
            to_daemon_instance_id: message.to_daemon_instance_id.clone(),
        }
    }
}

impl From<MessageDto> for SessionMessage {
    fn from(dto: MessageDto) -> Self {
        Self {
            to_session_id: dto.to_session_id,
            message_id: dto.message_id,
            reply_to: dto.reply_to,
            text: dto.text,
            to_daemon_instance_id: dto.to_daemon_instance_id,
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum KindDto {
    Activity,
    AttentionRequired,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SourceDto {
    ActivityStatus,
    AgentToolCall,
    Presenter,
    Agent,
    PendingQuestion,
    SessionEnded,
    PendingPassphrase,
    Message,
    TrunkCommit,
    WorkQueue,
    GithubPr,
    CodebaseConnection,
    Host,
    BecameIdle,
    BecameActive,
    AgentCaptured,
    HookRelay,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum LevelDto {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Serialize, Deserialize)]
struct AgentDto {
    title: String,
    body_markdown: String,
    level: LevelDto,
    sound: bool,
    link: String,
}

/// How a session's agent ended. `exit_code` is absent when no code was seen.
#[derive(Serialize, Deserialize)]
struct EndedDto {
    outcome: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    exit_code: Option<i32>,
}

#[derive(Serialize, Deserialize)]
struct QuestionDto {
    request_id: String,
    kind: String,
    tool_name: String,
    summary: String,
    questions: Vec<QuestionItemDto>,
}

#[derive(Serialize, Deserialize)]
struct QuestionItemDto {
    header: String,
    question: String,
    options: Vec<OptionDto>,
    multi_select: bool,
}

#[derive(Serialize, Deserialize)]
struct OptionDto {
    label: String,
    description: String,
}

impl From<&ProjectNotificationRecord> for RecordDto {
    fn from(record: &ProjectNotificationRecord) -> Self {
        Self {
            seq: record.seq,
            session_id: record.session_id.clone(),
            label: record.label.clone(),
            kind: record.kind.into(),
            source: record.source.into(),
            text: record.text.clone(),
            agent: record.agent.as_ref().map(AgentDto::from),
            question: record.question.as_ref().map(QuestionDto::from),
            ended: record.ended.as_ref().map(EndedDto::from),
            activity_status: record.activity_status.clone(),
            message: record.message.as_ref().map(MessageDto::from),
            at_unix_ms: record.at_unix_ms,
            orchestrator_session_id: record.orchestrator_session_id.clone(),
            daemon_instance_id: record.daemon_instance_id.clone(),
            origin_seq: record.origin_seq,
            relay_lost: record.relay_lost,
            activity: record.activity.as_ref().map(ActivityNoticeDto::from),
        }
    }
}

impl From<RecordDto> for ProjectNotificationRecord {
    fn from(dto: RecordDto) -> Self {
        Self {
            seq: dto.seq,
            session_id: dto.session_id,
            label: dto.label,
            kind: dto.kind.into(),
            source: dto.source.into(),
            text: dto.text,
            agent: dto.agent.map(AgentNotification::from),
            question: dto.question.map(QuestionNotice::from),
            ended: dto.ended.map(SessionEndNotice::from),
            activity_status: dto.activity_status,
            message: dto.message.map(SessionMessage::from),
            at_unix_ms: dto.at_unix_ms,
            orchestrator_session_id: dto.orchestrator_session_id,
            daemon_instance_id: dto.daemon_instance_id,
            origin_seq: dto.origin_seq,
            relay_lost: dto.relay_lost,
            activity: dto
                .activity
                .map(tddy_changeset_api::api::agent_activity::ActivityItemNotice::from),
        }
    }
}

impl From<SessionNotificationKind> for KindDto {
    fn from(kind: SessionNotificationKind) -> Self {
        match kind {
            SessionNotificationKind::Activity => Self::Activity,
            SessionNotificationKind::AttentionRequired => Self::AttentionRequired,
        }
    }
}

impl From<KindDto> for SessionNotificationKind {
    fn from(kind: KindDto) -> Self {
        match kind {
            KindDto::Activity => Self::Activity,
            KindDto::AttentionRequired => Self::AttentionRequired,
        }
    }
}

impl From<SessionNotificationSource> for SourceDto {
    fn from(source: SessionNotificationSource) -> Self {
        match source {
            SessionNotificationSource::ActivityStatus => Self::ActivityStatus,
            SessionNotificationSource::AgentToolCall => Self::AgentToolCall,
            SessionNotificationSource::Presenter => Self::Presenter,
            SessionNotificationSource::Agent => Self::Agent,
            SessionNotificationSource::PendingQuestion => Self::PendingQuestion,
            SessionNotificationSource::SessionEnded => Self::SessionEnded,
            SessionNotificationSource::PendingPassphrase => Self::PendingPassphrase,
            SessionNotificationSource::Message => Self::Message,
            SessionNotificationSource::TrunkCommit => Self::TrunkCommit,
            SessionNotificationSource::WorkQueue => Self::WorkQueue,
            SessionNotificationSource::GithubPr => Self::GithubPr,
            SessionNotificationSource::CodebaseConnection => Self::CodebaseConnection,
            SessionNotificationSource::Host => Self::Host,
            SessionNotificationSource::BecameIdle => Self::BecameIdle,
            SessionNotificationSource::BecameActive => Self::BecameActive,
            SessionNotificationSource::AgentCaptured => Self::AgentCaptured,
            SessionNotificationSource::HookRelay => Self::HookRelay,
        }
    }
}

impl From<SourceDto> for SessionNotificationSource {
    fn from(source: SourceDto) -> Self {
        match source {
            SourceDto::ActivityStatus => Self::ActivityStatus,
            SourceDto::AgentToolCall => Self::AgentToolCall,
            SourceDto::Presenter => Self::Presenter,
            SourceDto::Agent => Self::Agent,
            SourceDto::PendingQuestion => Self::PendingQuestion,
            SourceDto::SessionEnded => Self::SessionEnded,
            SourceDto::PendingPassphrase => Self::PendingPassphrase,
            SourceDto::Message => Self::Message,
            SourceDto::TrunkCommit => Self::TrunkCommit,
            SourceDto::WorkQueue => Self::WorkQueue,
            SourceDto::GithubPr => Self::GithubPr,
            SourceDto::CodebaseConnection => Self::CodebaseConnection,
            SourceDto::Host => Self::Host,
            SourceDto::BecameIdle => Self::BecameIdle,
            SourceDto::BecameActive => Self::BecameActive,
            SourceDto::AgentCaptured => Self::AgentCaptured,
            SourceDto::HookRelay => Self::HookRelay,
        }
    }
}

impl From<NotificationLevel> for LevelDto {
    fn from(level: NotificationLevel) -> Self {
        match level {
            NotificationLevel::Info => Self::Info,
            NotificationLevel::Success => Self::Success,
            NotificationLevel::Warning => Self::Warning,
            NotificationLevel::Error => Self::Error,
        }
    }
}

impl From<LevelDto> for NotificationLevel {
    fn from(level: LevelDto) -> Self {
        match level {
            LevelDto::Info => Self::Info,
            LevelDto::Success => Self::Success,
            LevelDto::Warning => Self::Warning,
            LevelDto::Error => Self::Error,
        }
    }
}

impl From<&SessionEndNotice> for EndedDto {
    fn from(ended: &SessionEndNotice) -> Self {
        Self {
            outcome: ended.outcome.clone(),
            exit_code: ended.exit_code,
        }
    }
}

impl From<EndedDto> for SessionEndNotice {
    fn from(ended: EndedDto) -> Self {
        Self {
            outcome: ended.outcome,
            exit_code: ended.exit_code,
        }
    }
}

impl From<&AgentNotification> for AgentDto {
    fn from(agent: &AgentNotification) -> Self {
        Self {
            title: agent.title.clone(),
            body_markdown: agent.body_markdown.clone(),
            level: agent.level.into(),
            sound: agent.sound,
            link: agent.link.clone(),
        }
    }
}

impl From<AgentDto> for AgentNotification {
    fn from(agent: AgentDto) -> Self {
        Self {
            title: agent.title,
            body_markdown: agent.body_markdown,
            level: agent.level.into(),
            sound: agent.sound,
            link: agent.link,
        }
    }
}

impl From<&QuestionNotice> for QuestionDto {
    fn from(question: &QuestionNotice) -> Self {
        Self {
            request_id: question.request_id.clone(),
            kind: question.kind.clone(),
            tool_name: question.tool_name.clone(),
            summary: question.summary.clone(),
            questions: question
                .questions
                .iter()
                .map(QuestionItemDto::from)
                .collect(),
        }
    }
}

impl From<QuestionDto> for QuestionNotice {
    fn from(question: QuestionDto) -> Self {
        Self {
            request_id: question.request_id,
            kind: question.kind,
            tool_name: question.tool_name,
            summary: question.summary,
            questions: question
                .questions
                .into_iter()
                .map(QuestionNoticeItem::from)
                .collect(),
        }
    }
}

impl From<&QuestionNoticeItem> for QuestionItemDto {
    fn from(item: &QuestionNoticeItem) -> Self {
        Self {
            header: item.header.clone(),
            question: item.question.clone(),
            options: item.options.iter().map(OptionDto::from).collect(),
            multi_select: item.multi_select,
        }
    }
}

impl From<QuestionItemDto> for QuestionNoticeItem {
    fn from(item: QuestionItemDto) -> Self {
        Self {
            header: item.header,
            question: item.question,
            options: item
                .options
                .into_iter()
                .map(QuestionNoticeOption::from)
                .collect(),
            multi_select: item.multi_select,
        }
    }
}

impl From<&QuestionNoticeOption> for OptionDto {
    fn from(option: &QuestionNoticeOption) -> Self {
        Self {
            label: option.label.clone(),
            description: option.description.clone(),
        }
    }
}

impl From<OptionDto> for QuestionNoticeOption {
    fn from(option: OptionDto) -> Self {
        Self {
            label: option.label,
            description: option.description,
        }
    }
}
