//! What an orchestrator's answer to its child's permission prompt or question comes to
//! (`#home-inbox` 6/8, 8/9): who answered, what was delivered, and why an answer was refused. The
//! answering itself stays in the implementation's `answers` module.

use std::path::Path;

use tddy_discovery_api::api::subagent::PermissionAnswer;

/// The answers this host delivers to the hooks its sessions hold open. Every refusal leaves the
/// waiting hook waiting.
pub trait SessionAnswers: Send + Sync {
    /// Deliver `answer` to the permission prompt `target` waits on, if `caller` is its
    /// orchestrator. `sessions_base` is the target's OS user's sessions base on this host.
    fn answer_permission(
        &self,
        sessions_base: &Path,
        this_daemon_instance_id: &str,
        caller: &AnsweringCaller,
        target: &str,
        answer: PermissionAnswer,
        message: Option<String>,
    ) -> Result<AnsweredPermission, AnswerRefusal>;

    /// Deliver `answers` to the question `target` waits on under `request_id`, if `caller` is its
    /// orchestrator.
    fn answer_question(
        &self,
        sessions_base: &Path,
        this_daemon_instance_id: &str,
        caller: &AnsweringCaller,
        target: &str,
        request_id: &str,
        answers: Vec<QuestionAnswer>,
    ) -> Result<AnsweredQuestion, AnswerRefusal>;
}

/// One answer to one question of an `AskUserQuestion` call: `question_index` (from 0),
/// `selected` labels, and `other` free text. The wire type, so the hook, the registry and the tool
/// speak one shape.
pub use tddy_service_interface::proto::activity::QuestionAnswer;

/// The tool a permission (not a question) is answered with, named by [`AnswerRefusal::NotAQuestion`].
pub const ANSWER_SESSION_PERMISSION: &str = "AnswerSessionPermission";

/// The tool a question (not a permission) is answered with, named by the refusal.
pub const ANSWER_SESSION_QUESTION: &str = "AnswerSessionQuestion";

/// The session answering, as its own host confirms it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnsweringCaller {
    pub session_id: String,
    /// The daemon that runs the caller; compared with the child's
    /// `orchestrator_daemon_instance_id` (absent there = the child's own host).
    pub daemon_instance_id: String,
}

/// A permission answer that was delivered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnsweredPermission {
    pub session_id: String,
    pub request_id: String,
    /// The orchestrator's session id.
    pub answered_by: String,
    /// The chosen option; empty when cancelled.
    pub option_id: String,
    pub cancelled: bool,
    pub at_unix_ms: u64,
}

/// A question answer that was delivered.
#[derive(Debug, Clone, PartialEq)]
pub struct AnsweredQuestion {
    pub session_id: String,
    pub request_id: String,
    /// The orchestrator's session id.
    pub answered_by: String,
    pub answers: Vec<QuestionAnswer>,
    pub at_unix_ms: u64,
}

/// Why an answer was refused. Every refusal leaves the waiting hook waiting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnswerRefusal {
    /// The caller is not the child's orchestrator: permission denied.
    NotTheOrchestrator {
        caller: String,
        target: String,
        /// Who is, when the child has one.
        orchestrator: Option<String>,
    },
    /// The request was answered already, by `by`.
    AlreadyAnswered { request_id: String, by: String },
    /// The child waits on no question under that id, or no hook is waiting on it any more (its
    /// wait timed out, and the person answers in Claude's terminal).
    UnknownRequest { request_id: String },
    /// The pending question is a question, not a permission.
    NotAPermission { request_id: String, kind: String },
    /// The option is not one the request offers.
    UnknownOption {
        request_id: String,
        option_id: String,
    },
    /// The pending question is a permission, not a question (`#home-inbox` 8/9).
    NotAQuestion { request_id: String, kind: String },
    /// The answers do not fit the question: an index it does not have, a label it does not offer, or
    /// several selections on a single-choice question (`#home-inbox` 8/9). `reason` says which.
    InvalidAnswers { request_id: String, reason: String },
    /// The child's pending question carries no `request_id` — a `tool` session's clarification,
    /// which is answered through its presenter, not here (`#home-inbox` 8/9).
    NoRequestId { session_id: String },
    /// The child's records could not be read, so nothing was delivered.
    Io(String),
}

impl std::fmt::Display for AnswerRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotTheOrchestrator {
                caller,
                target,
                orchestrator,
            } => write!(
                f,
                "permission denied: session {caller} is not the orchestrator of session {target} \
                 (its orchestrator is {})",
                orchestrator.as_deref().unwrap_or("none")
            ),
            Self::AlreadyAnswered { request_id, by } => {
                write!(
                    f,
                    "permission request '{request_id}' was already answered by {by}"
                )
            }
            Self::UnknownRequest { request_id } => write!(
                f,
                "no request '{request_id}' is pending on that session: nothing waits for its \
                 answer any more (the session may be asking it again under a new request_id; \
                 ReadSessionActivity names it)"
            ),
            Self::NotAPermission { request_id, kind } => write!(
                f,
                "pending question '{request_id}' is a {kind} question, not a permission: \
                 answer it with {ANSWER_SESSION_QUESTION}"
            ),
            Self::UnknownOption {
                request_id,
                option_id,
            } => write!(
                f,
                "permission request '{request_id}' offers no option '{option_id}'"
            ),
            Self::NotAQuestion { request_id, kind } => write!(
                f,
                "pending question '{request_id}' is a {kind} request, not a question: \
                 answer it with {ANSWER_SESSION_PERMISSION}"
            ),
            Self::InvalidAnswers { request_id, reason } => {
                write!(f, "answers to question '{request_id}' refused: {reason}")
            }
            Self::NoRequestId { session_id } => write!(
                f,
                "session {session_id}'s pending question carries no request_id: it is answered \
                 through the session's own presenter, not with {ANSWER_SESSION_QUESTION}"
            ),
            Self::Io(reason) => write!(f, "{reason}"),
        }
    }
}
