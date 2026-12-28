//! Asking the session's operator for a key's passphrase: who is asked, how long they have, and
//! what the prompt is about.

use std::time::Duration;

use async_trait::async_trait;

use super::outcome::AskpassOutcome;

/// How many passphrases the operator is asked for before the start is refused. The loader's
/// retry loop gives up after this many wrong answers in a row and refuses with
/// [`KeyRefusal::WrongPassphrases`](super::key::KeyRefusal::WrongPassphrases).
pub const MAX_PASSPHRASE_TRIES: usize = 3;

/// How long the operator has to answer.
///
/// Operator decision (2026-12-09): two minutes while they are at the start form; ten minutes for
/// an operation that interrupts a running session, where they may be elsewhere. Cancel ends either
/// at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptWait {
    /// A start, a resume or an add-project: the operator just pressed the button.
    AtStart,
    /// A running session's git, sync or reconnect.
    MidSession,
    /// Exactly this long: what is left of a session start's deadline, so an unanswered prompt
    /// ends — and its refusal names the key — before the start's deadline does.
    Within(Duration),
}

impl PromptWait {
    /// 120 s for [`Self::AtStart`], 600 s for [`Self::MidSession`], the bound itself for
    /// [`Self::Within`].
    #[must_use]
    pub fn ttl(&self) -> Duration {
        match self {
            Self::AtStart => Duration::from_secs(120),
            Self::MidSession => Duration::from_secs(600),
            Self::Within(bound) => *bound,
        }
    }
}

/// The operation a key is needed for, shown to the operator beside the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyOperation {
    /// A session's start clone.
    Clone,
    /// A fetch the daemon runs.
    Fetch,
    /// A push the daemon runs.
    Push,
    /// A worktree sync (fetch then push).
    WorktreeSync,
    /// Adding a project to a host, which clones it.
    AddProject,
    /// The agent's own `git` over SSH.
    AgentGit,
    /// The daemon's own ssh to a plain-ssh target.
    TargetConnection,
}

/// What a prompt is about, beyond the key: the session it serves (none for a host-level operation)
/// and the operation.
///
/// Stops at the prompt registry in this change: node 2 of `#key-unlock` puts it on the wire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptContext {
    pub session_id: Option<String>,
    pub operation: KeyOperation,
}

/// One request for a passphrase.
#[derive(Debug, Clone, Copy)]
pub struct PassphraseRequest<'a> {
    /// The GitHub user asked — the session's owner. Nobody else is shown the prompt.
    pub operator: &'a str,
    /// What the passphrase unlocks, as shown: `<key> on <machine>`. Never a secret.
    pub subject: &'a str,
    pub wait: PromptWait,
    pub context: &'a PromptContext,
}

/// Who answers for a key's passphrase.
#[async_trait]
pub trait OperatorPassphrase: Send + Sync {
    /// Raise `request` for its operator and wait, at most `request.wait.ttl()`, for the answer.
    async fn ask(&self, request: PassphraseRequest<'_>) -> AskpassOutcome;
}

/// Whether a locked key may be answered by asking the operator.
pub enum KeyPrompting<'a> {
    /// Nobody can be asked: the key's refusal is the answer.
    FailFast,
    /// Ask `operator` through `asker`, waiting `wait`, about `context`.
    AskOperator {
        operator: &'a str,
        asker: &'a dyn OperatorPassphrase,
        wait: PromptWait,
        context: PromptContext,
    },
}
