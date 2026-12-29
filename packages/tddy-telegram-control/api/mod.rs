//! The interface of `tddy-telegram-control`: pure command, callback, outcome, and display value
//! types, shortcut callback prefixes, and notification timing/size constants.
//!
//! The ports name only other interfaces (`tddy-telegram`'s, `tddy-projects`' and the git-exec
//! contract) and `std`; no deep-module types and no I/O.

use std::time::Duration;

use tddy_telegram_api::api::InlineKeyboardRows;

pub mod presenter_ports;
pub mod project_registry;
pub mod session_catalog;
pub mod session_identity;

pub use presenter_ports::{PresenterIntent, PresenterObserver};
pub use project_registry::{NoProjectRegistry, ProjectRegistry};
pub use session_catalog::{
    BranchOwner, ListedSession, ListedSessionStatus, NoSessionCatalog, SessionCatalog,
};
pub use session_identity::{NoSessionIdentity, SessionIdentityPort};

/// The most a single Telegram message may carry, in bytes of UTF-8.
pub const TELEGRAM_HTML_MESSAGE_MAX_BYTES: usize = 4096;

/// How long a pending-question alert is held before it reaches a chat.
///
/// A harness reports a permission request before its own policy settles it: Muse's hooks
/// are report-only, so an auto-review or allow-list decision seconds later never reaches the
/// daemon as a decision — the only signal is the session moving on (its tool running, its turn
/// ending). Holding the alert for this grace period lets that signal arrive first: a prompt
/// settled inside it was never waiting on a person, and no chat is told about it. A prompt
/// still pending when the period ends is sent exactly once, as it was before the hold.
pub const PENDING_QUESTION_ALERT_GRACE_PERIOD: Duration = Duration::from_secs(15);

pub const CHOOSE_NONE_CB_PREFIX: &str = "eli:mn:";
pub const CHOOSE_RECOMMENDED_CB_PREFIX: &str = "eli:mr:";

/// Stored when MultiSelect elicitation is emitted so **`Choose recommended`** can submit `recommended_other`
/// without stuffing it into Telegram `callback_data`.
#[derive(Clone, Debug)]
pub struct MultiSelectShortcutElicitationMeta {
    pub question_index: i32,
    pub recommended_other: String,
}

/// Simulated Telegram `/start-workflow` or reply payload.
#[derive(Debug, Clone)]
pub struct StartWorkflowCommand {
    pub chat_id: i64,
    pub user_id: u64,
    /// Full text after `/start-workflow` (trimmed).
    pub prompt: String,
}

/// Simulated Telegram `/start-claude <prompt>` command to launch a Claude Code CLI session.
#[derive(Debug, Clone)]
pub struct StartClaudeCommand {
    pub chat_id: i64,
    pub user_id: u64,
    /// Full text after `/start-claude` (trimmed) — seeds the first user prompt for the CLI.
    pub prompt: String,
}

/// Simulated Telegram `/start-cursor <prompt>` command to launch a Cursor Agent CLI session.
#[derive(Debug, Clone)]
pub struct StartCursorCommand {
    pub chat_id: i64,
    pub user_id: u64,
    pub prompt: String,
}

/// Simulated Telegram `/start-agent <prompt>` command: start any CLI agent the host's registry
/// offers — the agent keyboard comes before the project keyboard.
#[derive(Debug, Clone)]
pub struct StartAgentCommand {
    pub chat_id: i64,
    pub user_id: u64,
    /// Full text after `/start-agent` (trimmed) — seeds the first user prompt for the CLI.
    pub prompt: String,
}

/// Simulated Telegram `/chain-workflow` (stacked session) with feature text; parent session is
/// selected in a first step before project / integration base / agent (PRD).
#[derive(Debug, Clone)]
pub struct ChainWorkflowCommand {
    pub chat_id: i64,
    pub user_id: u64,
    /// Full text after `/chain-workflow` (trimmed) — same role as [`StartWorkflowCommand::prompt`].
    pub prompt: String,
}

/// Inline keyboard callback for recipe / demo / elicitation (opaque payload string).
#[derive(Debug, Clone)]
pub struct TelegramCallback {
    pub chat_id: i64,
    pub user_id: u64,
    pub callback_data: String,
}

/// Outbound Telegram message captured by the harness (text + optional inline keyboard).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedTelegramMessage {
    pub chat_id: i64,
    pub text: String,
    /// Row-major inline keyboard: `(button label, callback_data)` per button.
    pub inline_keyboard: InlineKeyboardRows,
}

/// Result of handling `/start-workflow`: session id + anything sent to Telegram.
#[derive(Debug, Clone)]
pub struct StartWorkflowOutcome {
    pub session_id: String,
    pub messages: Vec<CapturedTelegramMessage>,
}

/// Result of handling `/start-claude`: session id + anything sent to Telegram.
#[derive(Debug, Clone)]
pub struct StartClaudeOutcome {
    pub session_id: String,
    pub messages: Vec<CapturedTelegramMessage>,
}

/// Result of handling `/start-cursor`.
#[derive(Debug, Clone)]
pub struct StartCursorOutcome {
    pub session_id: String,
    pub messages: Vec<CapturedTelegramMessage>,
}

/// Result of handling `/start-agent`: the pending session's id + anything sent to Telegram.
#[derive(Debug, Clone)]
pub struct StartAgentOutcome {
    pub session_id: String,
    pub messages: Vec<CapturedTelegramMessage>,
}

/// Bytes sent to the presenter / workflow input layer (must match web RPC encoding for the same UI action).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresenterInputPayload {
    pub bytes: Vec<u8>,
}

/// Workflow step identifier used only in tests to compare with web approval transitions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowTransitionKind {
    PlanReviewApproved,
    ElicitationSubmitted,
}

/// A single session entry formatted for Telegram display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelegramSessionEntry {
    pub session_id: String,
    pub label: String,
    pub status: String,
    pub workflow_state: String,
    pub elapsed_display: String,
    pub is_active: bool,
}

/// Result of `/sessions` command: one page of session entries + whether more pages exist.
#[derive(Debug, Clone)]
pub struct SessionListPage {
    pub entries: Vec<TelegramSessionEntry>,
    pub has_more: bool,
    pub next_offset: usize,
}

/// Result of `/delete <session_id>` command.
#[derive(Debug, Clone)]
pub struct DeleteSessionOutcome {
    pub session_id: String,
    pub confirmation_message: CapturedTelegramMessage,
}

/// Result of entering a session workflow from the session list.
#[derive(Debug, Clone)]
pub struct EnterSessionOutcome {
    pub session_id: String,
    pub messages: Vec<CapturedTelegramMessage>,
}
