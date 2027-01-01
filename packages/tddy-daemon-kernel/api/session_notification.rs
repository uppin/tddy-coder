//! One thing that happened in one session, as the session-notification bus carries it.
//!
//! In the kernel's interface rather than with the bus
//! (`tddy_session_activity::session_notifications`), so the operator-channel port can name it and
//! a subsystem can raise or read one without depending on either implementation.

use tddy_accounts_api::api::VaultOperation;
use tddy_ssh_key_api::api::KeyOperation;

/// Whether a notification asks the operator for something, or merely reports progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionNotificationKind {
    /// The agent is working. Drives the drawer's blinking green dot; sent to no chat.
    Activity,
    /// The session is blocked on the operator, or has finished a turn and is waiting for them.
    AttentionRequired,
}

/// Which of the daemon's inbound paths raised a notification.
///
/// Subscribers filter on this: Telegram's operator channel takes the activity-status path only,
/// because the presenter's elicitations already reach it through
/// [`OperatorChannel::on_presenter_event`](crate::api::operator_channel::OperatorChannel::on_presenter_event)
/// with their inline keyboards attached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionNotificationSource {
    /// `ReportSessionStatus` — the per-worktree claude-cli / cursor-cli hooks.
    ActivityStatus,
    /// `ReportAgentActivity` — the agent's own tool loop.
    AgentToolCall,
    /// `PresenterObserver.ObserveEvents` — a `tddy-coder` workflow session's presenter.
    Presenter,
    /// `ReportOperatorNotification` — the agent's own words, sent with `tddy-tools notify`. Carries
    /// an [`AgentNotification`] (`#home-inbox` 1/8).
    Agent,
    /// `ReportSessionStatus` carrying a structured question — a claude-cli permission prompt or
    /// `AskUserQuestion` call. Carries a [`QuestionNotice`] (`#home-inbox` 3/8).
    PendingQuestion,
    /// The session manager — the agent of the session's main terminal ended. Carries a
    /// [`SessionEndNotice`] (`#activity-wake` 1/3).
    SessionEnded,
    /// The host prompts — a key passphrase prompt for the session was raised, or resolved.
    /// Carries a [`PassphraseNotice`] (`#key-unlock` 2/7). Raised attention-required, resolved as
    /// activity; the drawer, the session view and the desktop show it to the session's owner.
    PendingPassphrase,
    /// `PostSessionMessage` — one session's message to another; the notification's `session_id`
    /// is the sender. Carries a [`SessionMessage`] (`#activity-wake` 5/5). Not for the operator:
    /// the project log keeps it for its recipient's inbox and for whoever watches its sender, and
    /// the drawer, Telegram and the desktop skip it.
    Message,
    /// The trunk watcher — a commit landed on (or a force-push rewrote) the project's remote trunk
    /// (`#orchestra` 5/9). One per subscribed orchestrator: the notification's `session_id` is that
    /// orchestrator, so it is the orchestrator's own activity; `text` is one line naming the trunk
    /// ref, the commit and its subject. Not for the operator: the drawer, Telegram and the desktop
    /// skip it.
    TrunkCommit,
    /// A work item of the session's own queue was moved — reordered, or given other parents
    /// (`#workqueue` 8/14). The notification's `session_id` is the queue's owner, so it is the
    /// owner's own activity; `text` is one line naming the item, the change and who made it. Its
    /// `kind` says whether to wake the owner: `AttentionRequired` for a move anyone but the owner's
    /// own agent made, `Activity` for one its own agent made (recorded, never delivered). Not for
    /// the operator: the drawer, Telegram and the desktop skip it.
    WorkQueue,
    /// The PR watcher — a pull request the session subscribes to changed on GitHub: merged,
    /// closed, reopened, readied, pushed, its checks settled, reviewed or commented. The
    /// notification's `session_id` is the subscriber, so it is its own activity; `text`
    /// is one line naming the PR and the change. Not for the operator.
    GithubPr,
    /// A split-repo session's codebase host left or rejoined the common room.
    /// The notification's `session_id` is **the split session itself** (not a subscriber), so it
    /// is that session's activity: whoever watches the session sees it. `text` is one line naming
    /// the host and the transition. The operator surfaces it reaches are the watchers, the
    /// project log and the session's own agent.
    CodebaseConnection,
    /// A host on the session's hosts roster changed (`#host-roster` 8/10): its shutdown was
    /// scheduled, extended or cancelled; it was added by hand; it started, stopped, became
    /// unreachable or reachable again; one of its start/stop tasks ended. The notification's
    /// `session_id` is **the roster's owner**, so it is that session's own activity; `text` is one
    /// line naming the host and the change. Not for the operator.
    Host,
    /// `ReportSessionStatus` — the session's agent left a turn: it was active (`Running`,
    /// `ExecutingTool`) and now is not, or it just came up (`#automations` 1/4). Carries the
    /// reported status in `activity_status`. Machine signal for watches and automations, not for
    /// the operator.
    BecameIdle,
    /// `ReportSessionStatus` — the session's agent started a turn: it was idle and now reports
    /// `Running` or `ExecutingTool` (`#automations` 1/4). Not for the operator.
    BecameActive,
    /// A termination task — or, with `#hard-stop` 4/5, the freeze watchdog — captured a session's
    /// agent (`#hard-stop` 2/5). Carries a [`CaptureNotice`]: where the capture is and why it was
    /// taken. AttentionRequired: the operator should know a capture exists.
    AgentCaptured,
    /// The hook-log follower of a session whose agent runs on a target — the only way that
    /// session's hooks and `tddy-tools send` messages reach this daemon — is not receiving them:
    /// it stalled (the log grows but nothing is delivered), the target cannot be reached, or no
    /// follower runs for the session at all; or it caught up again, with the summary of the
    /// backlog it delivered. The notification's `session_id` is **the target session itself**, so
    /// every watch of that session sees it, whatever kinds the watch asks for: it says the events
    /// that watch waits for cannot arrive. `text` is one line naming the log, the byte and why.
    HookRelay,
}

impl SessionNotificationSource {
    /// Whether a notification of this source belongs to one session rather than to the operator: a
    /// message is its recipient's, a trunk commit its orchestrator's, a queue move its owner's, a
    /// PR change its subscriber's. The operator surfaces (the drawer, Telegram, the desktop,
    /// `ReadProjectNotifications`) skip it.
    pub fn is_a_sessions_own(self) -> bool {
        matches!(
            self,
            Self::Message | Self::TrunkCommit | Self::WorkQueue | Self::GithubPr | Self::Host
        )
    }

    /// Whether a notification of this source is for the operator's surfaces (the drawer,
    /// Telegram, the desktop, `ReadProjectNotifications`): false for a session's own sources and
    /// for the idle/active transitions, which are machine signal (`#automations` 1/4).
    pub fn reaches_the_operator(self) -> bool {
        !self.is_a_sessions_own() && !matches!(self, Self::BecameIdle | Self::BecameActive)
    }
}

/// How an agent grades what it is telling its operator. Chosen by the agent (`tddy-tools notify
/// --level`); a surface may colour or iconify by it, and none of them filters on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NotificationLevel {
    /// Neutral news — the default when the agent names no level.
    #[default]
    Info,
    /// Something the operator asked for has finished well.
    Success,
    /// Something needs a look, but nothing has stopped.
    Warning,
    /// Something failed or is blocked.
    Error,
}

/// What an agent wrote for its operator: the structured content of a
/// [`SessionNotificationSource::Agent`] notification.
///
/// Carried beside [`SessionNotification::text`] rather than folded into it, because each surface
/// renders it differently — Telegram turns the markdown body into its HTML subset, a desktop
/// notification shows it as plain text — and none of them can recover structure from a flattened
/// line.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AgentNotification {
    /// One line, trimmed, 1–200 characters
    /// ([`crate::api::agent_notification_limits::validate_agent_notification`]).
    pub title: String,
    /// Markdown, at most 2,000 characters; empty when the agent sent a title alone.
    pub body_markdown: String,
    pub level: NotificationLevel,
    /// Whether the agent asked for an audible alert. Telegram sends a message without it silently.
    pub sound: bool,
    /// The session's web route, `#/sessions/<id>?host=<daemon instance>`.
    pub link: String,
}

/// What a claude-cli session is asking: the structured content of a
/// [`SessionNotificationSource::PendingQuestion`] notification.
///
/// A mirror of `tddy_changeset::pending_question::PendingQuestion` rather than a re-export,
/// because this crate does not depend on `tddy-changeset`; `tddy-session-activity` builds it from
/// the record (`question_notice_for`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QuestionNotice {
    /// The id the question is answered by. One notification is published per id.
    pub request_id: String,
    /// `permission`, `select` or `multi_select`.
    pub kind: String,
    pub tool_name: String,
    /// One line: a permission's input summary, or the first question's text.
    pub summary: String,
    /// Every question an `AskUserQuestion` asked; empty for a permission.
    pub questions: Vec<QuestionNoticeItem>,
}

/// One question of an `AskUserQuestion` call.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QuestionNoticeItem {
    pub header: String,
    pub question: String,
    pub options: Vec<QuestionNoticeOption>,
    pub multi_select: bool,
}

/// One choice offered by a [`QuestionNoticeItem`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QuestionNoticeOption {
    pub label: String,
    pub description: String,
}

/// How a session's agent ended: the structured content of a
/// [`SessionNotificationSource::SessionEnded`] notification, so a reader branches on the exit code
/// rather than parsing [`SessionNotification::text`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SessionEndNotice {
    /// `exit code 3`, `exit code unknown`, `stopped by the daemon`, or a failure's message — the
    /// words the daemon's `main exited` log line uses.
    pub outcome: String,
    /// The agent's exit code, when one was seen.
    pub exit_code: Option<i32>,
}

/// A key passphrase prompt a session waits on: the structured content of a
/// [`SessionNotificationSource::PendingPassphrase`] notification (`#key-unlock` 2/7).
///
/// Never carries the key path or any secret: the bus is scoped to the OS user, while a prompt
/// belongs to the GitHub user it was raised for, who reads the subject from `StreamHostPrompts`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassphraseNotice {
    /// The host that raised the prompt, which the answer goes to.
    pub daemon_instance_id: String,
    pub prompt_id: String,
    /// What the key is needed for.
    pub operation: KeyOperation,
    pub expires_at_unix_ms: i64,
    /// The prompt was answered, expired or was cancelled.
    pub resolved: bool,
    /// What is being unlocked: a key, or the owner's credential vault (`#vault-prompt` 3/5).
    pub kind: PassphraseKind,
    /// What the vault is needed for, when `kind` is [`PassphraseKind::CredentialVault`]
    /// (`#vault-prompt` 5/5); `None` for a key prompt and for a vault prompt raised before this
    /// field existed.
    pub vault_operation: Option<VaultOperation>,
}

/// What a [`PassphraseNotice`] unlocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PassphraseKind {
    /// A private SSH key.
    #[default]
    SshKey,
    /// The session owner's credential vault on the raising daemon, which is locked.
    CredentialVault,
}

/// A capture of a session's agent: the structured content of a
/// [`SessionNotificationSource::AgentCaptured`] notification (`#hard-stop` 2/5).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CaptureNotice {
    /// Why it was taken: `stop-grace-expired` (`tddy_process_capture::CaptureTrigger::label`).
    pub trigger: String,
    /// The capture directory, holding one file per tool and a `summary.json`.
    pub path: std::path::PathBuf,
    /// The agent root that was captured.
    pub pid: u32,
}

/// What one session sent another: the structured content of a
/// [`SessionNotificationSource::Message`] notification, whose `session_id` is the sender
/// (`#activity-wake` 5/5).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SessionMessage {
    /// The recipient: a session of the sender's project, of the same OS user — on this host, or on
    /// [`Self::to_daemon_instance_id`].
    pub to_session_id: String,
    /// `m-` and a UUID: what a reply names as its `reply_to`.
    pub message_id: String,
    /// The message this one replies to, which the sender received.
    pub reply_to: Option<String>,
    /// The message itself: non-empty, at most 8 KiB.
    pub text: String,
    /// The host the recipient runs on, when it is not the sender's: the daemon the sender's host
    /// relays the message to (n5, cross-host messages). `None` for a recipient on the sender's host.
    pub to_daemon_instance_id: Option<String>,
}

/// One thing that happened in one session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionNotification {
    pub session_id: String,
    /// The OS user whose sessions directory this session lives in — the operator it belongs to.
    ///
    /// Server-side only, and deliberately kept off the wire: it is an authorization fact, not
    /// something a browser renders. `StreamSessionNotifications` matches it against the OS user
    /// the subscribing token maps to and relays only what matches, so a daemon serving several
    /// operators never hands one of them another's session ids, repository names or
    /// operator-facing prose. A notification that names no owner belongs to nobody and reaches no
    /// client — the safe answer to an unresolvable owner is to deliver it to no one, never to
    /// everyone.
    pub os_user: String,
    /// The session's display label —
    /// [`session_display_label`](tddy_changeset_api::api::session_label::session_display_label),
    /// so a chat message and a drawer row name the same session identically.
    pub label: String,
    pub kind: SessionNotificationKind,
    pub source: SessionNotificationSource,
    /// Operator-facing line. Telegram sends it verbatim; the web shows it as the dot's tooltip.
    pub text: String,
    /// What the agent wrote, for a [`SessionNotificationSource::Agent`] notification; `None` for
    /// every other source, whose `text` is the whole of what they say.
    pub agent: Option<AgentNotification>,
    /// What the session is asking, for a [`SessionNotificationSource::PendingQuestion`]
    /// notification — and for the `ActivityStatus` one that follows the same prompt, so a surface
    /// that already told the operator can tell it is the same prompt. `None` otherwise.
    pub question: Option<QuestionNotice>,
    /// How the agent ended, for a [`SessionNotificationSource::SessionEnded`] notification;
    /// `None` for every other source.
    pub ended: Option<SessionEndNotice>,
    /// The capture, for a [`SessionNotificationSource::AgentCaptured`] notification; `None` for
    /// every other source (`#hard-stop` 2/5). Server-side only.
    pub captured: Option<CaptureNotice>,
    /// The hook-reported status an [`SessionNotificationSource::ActivityStatus`] notification was
    /// raised for (`Done`, `WaitingForInput`, …), so a session watch can tell a finished turn from
    /// a wait for input (`#activity-wake` 2/3); `None` for every other source. Server-side only.
    pub activity_status: Option<String>,
    /// What one session sent another, for a [`SessionNotificationSource::Message`] notification;
    /// `None` for every other source (`#activity-wake` 5/5).
    pub message: Option<SessionMessage>,
    /// The tool call that ended, for an [`SessionNotificationSource::AgentToolCall`]
    /// notification published for a watch that asks for `activity` on its session; `None` for
    /// every other source, and for the tool-call notifications a session raises for its drawer
    /// alone. Server-side only.
    pub activity: Option<tddy_changeset_api::api::agent_activity::ActivityItemNotice>,
    /// The key passphrase prompt the session waits on, for a
    /// [`SessionNotificationSource::PendingPassphrase`] notification; `None` for every other source
    /// (`#key-unlock` 2/7).
    pub passphrase: Option<PassphraseNotice>,
    /// Epoch milliseconds. The web ages activity out of its blink window against this, so it is
    /// the moment the event happened, never the moment a client read it.
    pub at_unix_ms: u64,
}
