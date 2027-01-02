//! What `SendSessionMessage` and `ResumeSession` need from their host, and what they answer.

use async_trait::async_trait;
use tddy_worktree_service_rules::session_target::SessionTarget;

use crate::api::project_home::ProjectHomePort;

/// How a message reached the session's agent: the `delivered_via` of a `SendSessionMessage` answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnDelivery {
    /// Pasted into the session's main terminal, then — once the agent echoed the paste, or after
    /// the wait for an echo ran out (`echo_seen: false`) — the submit key its spec names.
    TerminalPaste { echo_seen: bool },
    /// Sent as a prompt over the session's ACP connection.
    AcpPrompt,
}

impl TurnDelivery {
    /// The word the answer spells it with: `terminal_paste` or `acp_prompt`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TerminalPaste { .. } => "terminal_paste",
            Self::AcpPrompt => "acp_prompt",
        }
    }

    /// Whether the agent echoed a pasted message before it was submitted; `None` for a delivery
    /// that pastes nothing.
    pub fn echo_seen(self) -> Option<bool> {
        match self {
            Self::TerminalPaste { echo_seen } => Some(echo_seen),
            Self::AcpPrompt => None,
        }
    }
}

/// What a `ResumeSession` did: the `outcome` of its answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResumeOutcome {
    /// The session was stopped and is now resumed, and its first message, if any, delivered as
    /// `message` says.
    Resumed { message: Option<TurnDelivery> },
    /// The session was already running; nothing was done.
    Running,
}

impl ResumeOutcome {
    /// The word the answer spells it with: `resumed` or `running`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Resumed { .. } => "resumed",
            Self::Running => "running",
        }
    }

    /// Whether the resumed agent echoed its pasted first message before it was submitted; `None`
    /// when no message was pasted.
    pub fn echo_seen(self) -> Option<bool> {
        match self {
            Self::Resumed { message } => message.and_then(TurnDelivery::echo_seen),
            Self::Running => None,
        }
    }
}

/// What the tools need from the daemon beyond the target resolver: delivering a turn to a session on
/// this host, and resuming one.
#[async_trait]
pub trait ProjectHomeTurnPort: ProjectHomePort {
    /// Deliver `text` to `target`'s agent as one new turn, by the `turn_input` its agent's spec
    /// declares, without changing who holds its terminal's control lease. An error names why
    /// nothing was delivered: the agent declares no `turn_input` (naming the agent), the session is
    /// stopped (naming `ResumeSession`), or it waits on a permission prompt or a question (naming
    /// the answer tools).
    ///
    /// The default refuses, so a port that delivers nothing need not name it.
    async fn send_session_message(
        &self,
        target: &SessionTarget,
        text: &str,
    ) -> Result<TurnDelivery, String> {
        let _ = (target, text);
        Err(NO_TURN_DELIVERY.to_string())
    }

    /// Resume `target` as `ResumeSession` does, then deliver `message`, if any, as its first turn
    /// once its agent's terminal is ready. [`ResumeOutcome::Running`] for a session that is already
    /// running, which is left alone. An error names why it was not resumed.
    ///
    /// The default refuses, so a port that resumes nothing need not name it.
    async fn resume_session(
        &self,
        target: &SessionTarget,
        message: Option<&str>,
    ) -> Result<ResumeOutcome, String> {
        let _ = (target, message);
        Err(NO_RESUME.to_string())
    }
}

/// The refusal of a port that delivers no turns.
pub const NO_TURN_DELIVERY: &str = "this host delivers no session messages";
/// The refusal of a port that resumes no sessions.
pub const NO_RESUME: &str = "this host resumes no sessions";
